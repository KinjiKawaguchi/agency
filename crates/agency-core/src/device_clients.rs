//! What kind of client asked for a device to be added, kept so that the lists of devices can show an icon by it
//! (docs/protocol.md, "What a device is, for the eye"). It is what the app said of itself: nothing but those lists reads
//! it, and a failure to keep or read it fails no request and no list.
use crate::error::Result;
use crate::node::Node;
use agency_proto::client::GuestRef;
use agency_proto::client_version::Platform;
use agency_proto::clock::{self, Duration};
use agency_proto::device_client::DeviceClient;
use agency_proto::org::{Custody, Device};
use agency_proto::{Id, PublicKey};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// How long an entry of a device that no org lists is kept: longer than a request (`devices::REQUEST_SECONDS`) and then
/// a change held for the root key (`PENDING_ROOT_DAYS`) can wait.
pub const UNLISTED_DAYS: i64 = 14;
/// The most entries of devices that no org lists, for the owner and for each guest apart, as the requests have
/// (`devices::MAX_REQUESTS`): what one asks never takes the place of another's. The oldest go first.
pub const MAX_UNLISTED: usize = 100;

/// The word an app's platform is kept as.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ClientWord {
    Known(DeviceClient),
    /// A word of a later version, in a file this one went back to: kept as it is, and told to nobody.
    Later(String),
}

/// What an app said of itself when it asked for its device to be added.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotedClient {
    pub client: ClientWord,
    pub requested_at: String,
    /// The guest that asked; none for the owner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guest: Option<GuestRef>,
}

/// By the id a device gets from its key (`PublicKey::device_id`).
pub type DeviceClients = BTreeMap<Id, NotedClient>;

/// Notes the platform of the app that asked, for `guest` or the owner, for the device of `key`. The caller holds the lock of the device requests, so
/// that two requests at once are both kept.
pub(crate) fn note(node: &Node, key: &PublicKey, guest: Option<GuestRef>, platform: Platform) {
    let new = NotedClient {
        client: ClientWord::Known(platform.into()),
        requested_at: node.now_text(),
        guest,
    };
    if let Err(error) = try_note(node, &key.device_id(), new) {
        node.journal().warn(
            "device-client",
            &format!("could not note what kind of client asked to be added ({error})"),
        );
    }
}

fn try_note(node: &Node, device: &Id, new: NotedClient) -> Result<()> {
    let listed = listed(node)?;
    let noted = node.store().device_clients()?;
    if listed.contains(device) || noted.get(device).is_some_and(|one| is_recent(node, one)) {
        return Ok(());
    }
    let (kept, mut unlisted): (Vec<_>, Vec<_>) = noted
        .into_iter()
        .filter(|(id, one)| id != device && (listed.contains(id) || is_recent(node, one)))
        .partition(|(id, one)| listed.contains(id) || one.guest != new.guest);
    unlisted.sort_by(|a, b| b.1.requested_at.cmp(&a.1.requested_at));
    let all = kept
        .into_iter()
        .chain(unlisted.into_iter().take(MAX_UNLISTED - 1))
        .chain([(device.clone(), new)])
        .collect();
    node.store().save_device_clients(&all)
}

/// Every device an org of this node lists, by the id its key gives it.
fn listed(node: &Node) -> Result<BTreeSet<Id>> {
    Ok(node
        .store()
        .read_orgs()?
        .iter()
        .flat_map(|doc| &doc.body.people)
        .flat_map(|person| &person.devices)
        .map(|device| device.public_key.device_id())
        .collect())
}

fn is_recent(node: &Node, one: &NotedClient) -> bool {
    clock::parse(&one.requested_at)
        .is_some_and(|at| node.now() - at <= Duration::days(UNLISTED_DAYS))
}

/// What the node knows of the kinds, read once for a list.
pub(crate) struct KnownClients(DeviceClients);

impl KnownClients {
    /// What is kept; nothing when it cannot be read, since a list of devices never fails for an icon.
    pub(crate) fn read(node: &Node) -> Self {
        Self(node.store().device_clients().unwrap_or_default())
    }

    /// What the app said when it asked; else a browser, for a key that is a browser's by its signed custody.
    pub(crate) fn of(&self, device: &Device) -> Option<DeviceClient> {
        self.0
            .get(&device.public_key.device_id())
            .and_then(|one| match &one.client {
                ClientWord::Known(client) => Some(*client),
                ClientWord::Later(_) => None,
            })
            .or_else(|| (device.custody == Some(Custody::Browser)).then_some(DeviceClient::Browser))
    }

    /// The kinds of `devices`, by their ids: only of those that are known.
    pub(crate) fn of_all<'a>(
        &self,
        devices: impl IntoIterator<Item = &'a Device>,
    ) -> BTreeMap<Id, DeviceClient> {
        devices
            .into_iter()
            .filter_map(|device| Some((device.id.clone(), self.of(device)?)))
            .collect()
    }
}
