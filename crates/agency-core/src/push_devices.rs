//! Push registrations follow the devices of whoever registered them (docs/protocol.md, "Push notifications"):
//! the account's for the owner's, and the member's in its org for a guest's. A registration may name the
//! device it belongs to; it is accepted only for a current device of its own, and it is dropped when a
//! definition no longer has that device, so that a removed or lost device gets no more notices.
use crate::devices::{current_device_ids, my_devices};
use crate::error::{Error, Result};
use crate::node::Node;
use crate::push::remove_tokens;
use crate::web_push::remove_subscriptions;
use agency_proto::client::GuestRef;
use agency_proto::org::SignedOrg;
use agency_proto::Id;
use std::collections::BTreeMap;

/// The current devices of whoever a registration is of: the account's (`None`), or a guest's, which are the
/// member's in the guest's org.
fn device_ids_of(node: &Node, whose: Option<&GuestRef>) -> Result<Vec<Id>> {
    let Some(guest) = whose else {
        return current_device_ids(node);
    };
    Ok(node
        .store()
        .load_org(&guest.org)?
        .map_or_else(Vec::new, |doc| {
            my_devices(&doc.body, &guest.member)
                .iter()
                .map(|device| device.id.clone())
                .collect()
        }))
}

/// The device a registration names, if it is one of the current devices of whoever registers it.
pub(crate) fn check_device(
    node: &Node,
    whose: Option<&GuestRef>,
    device: Option<Id>,
) -> Result<Option<Id>> {
    let Some(device) = device else {
        return Ok(None);
    };
    if device_ids_of(node, whose)?.contains(&device) {
        return Ok(Some(device));
    }
    Err(Error::bad_request(
        "the device is not one of this account's devices",
    ))
}

/// Keeps a definition and drops the push registrations of every device it no longer has. Every definition
/// this node writes or learns is kept through here. Once the version is saved it is taken: a follow-up that fails
/// (the orgs cannot all be read) is logged, and the next push pass or definition runs it again, so a caller is never
/// told that a version it kept was not.
pub(crate) fn keep_org(node: &Node, doc: &SignedOrg) -> Result<()> {
    node.store().save_org(doc)?;
    let follow_ups = [
        (
            "note of when the version was taken",
            crate::convergence::note_taken(node, doc),
        ),
        (
            "readers of departed members",
            crate::read_auth::drop_departed_readers(node),
        ),
        (
            "registrations of removed devices",
            drop_removed_devices(node),
        ),
    ];
    for (what, result) in follow_ups {
        if let Err(error) = result {
            node.journal().warn(
                "org",
                &format!(
                    "the version of org {} is kept; dropping the {what} failed: {}",
                    doc.body.org, error.message
                ),
            );
        }
    }
    Ok(())
}

/// The devices that are current for each owner of a registration (the account's, and each guest's), read once each, the
/// first time they are asked for. A registration that names no device is of no device that can go.
pub(crate) struct CurrentDevices<'a> {
    node: &'a Node,
    read: Vec<(Option<GuestRef>, Vec<Id>)>,
}

impl<'a> CurrentDevices<'a> {
    pub(crate) fn new(node: &'a Node) -> Self {
        Self {
            node,
            read: Vec::new(),
        }
    }

    /// Whether a registration of `device` by `whose` is of a device that is current now.
    pub(crate) fn holds(&mut self, whose: Option<&GuestRef>, device: Option<&Id>) -> Result<bool> {
        let Some(device) = device else {
            return Ok(true);
        };
        let at = match self.read.iter().position(|(one, _)| one.as_ref() == whose) {
            Some(at) => at,
            None => {
                self.read
                    .push((whose.cloned(), device_ids_of(self.node, whose)?));
                self.read.len() - 1
            }
        };
        Ok(self.read[at].1.contains(device))
    }
}

/// What was dropped for one device: how many APNs tokens and how many browsers' subscriptions.
#[derive(Default)]
struct Dropped {
    tokens: Vec<String>,
    subscriptions: Vec<String>,
}

/// Drops the registrations of every device that is not current any more.
pub(crate) fn drop_removed_devices(node: &Node) -> Result<()> {
    let mut devices = CurrentDevices::new(node);
    let mut removed = |whose: Option<GuestRef>, device: Option<Id>| -> Result<Option<Id>> {
        let is_current = devices.holds(whose.as_ref(), device.as_ref())?;
        Ok(device.filter(|_| !is_current))
    };
    let mut dropped: BTreeMap<Id, Dropped> = BTreeMap::new();
    for one in node.store().push_tokens()? {
        if let Some(device) = removed(one.guest, one.device)? {
            dropped.entry(device).or_default().tokens.push(one.token);
        }
    }
    for one in node.store().web_subscriptions()? {
        if let Some(device) = removed(one.guest, one.device)? {
            dropped
                .entry(device)
                .or_default()
                .subscriptions
                .push(one.id);
        }
    }
    for (device, gone) in &dropped {
        remove_tokens(node, &gone.tokens)?;
        remove_subscriptions(node, &gone.subscriptions)?;
        node.journal().info(
            "push",
            &format!(
                "dropped the push registrations of device {device}, which the account no longer has (push tokens: {}, browser subscriptions: {})",
                gone.tokens.len(),
                gone.subscriptions.len()
            ),
        );
    }
    Ok(())
}
