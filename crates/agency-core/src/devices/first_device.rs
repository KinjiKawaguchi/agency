//! A person's first device in an org, approved from a device they already have in another org (agency#2736). The
//! protocol takes a first device only signed by the account key, which this home node holds, so the home node signs the
//! add with it, and only for an approval it can trust as the person's own:
//!
//! - signed by a device of this account listed in an org whose root key this node can be shown to hold at that moment, so that no other org's
//!   root, which lists whatever devices it likes for its members, can make this node use the account key;
//! - that device's key kept in hardware: a browser key can be read by a program running as the same OS user, which
//!   could make a request and approve it, pairing code and all;
//! - for an org where the account has no device yet (after the first, a device of that org approves);
//! - naming an open request's key by its pairing code (the device id), with no higher custody than the request asked;
//! - fresh.
//!
//! The add is then an ordinary first-device change, so the org's root holds it for presence when the new key is held
//! apart from files (`custody_needs_presence`).
use super::{add_change, open_requests, submit_device_change, DeviceRequestRecord};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use agency_proto::client::DeviceChangeResult;
use agency_proto::clock::OffsetDateTime;
use agency_proto::message::is_fresh_at;
use agency_proto::org::{OrgDefinition, SignedOrg};
use agency_proto::{Custody, Device, DeviceChange, DeviceOp, Id, Kind, Signed};

/// Why an approval of a first device is refused, each a fixed sentence (no key, no id of another org).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The approval is for another account than this node's.
    OtherAccount,
    /// The org is not one this account belongs to.
    NotMember,
    /// The account already has a device in the org: one of them approves.
    HasDevice,
    /// It does not add a device.
    NotAnAdd,
    /// No open request of this account names the key.
    NoRequest,
    /// The device id is not the request key's pairing code.
    WrongCode,
    /// The approval says a key kept better than the request did.
    Raised,
    /// No hardware device of this account, in an org whose root key is on this node, signed it.
    NotTrusted,
    /// Too old or too far ahead.
    NotFresh,
}

impl Refused {
    pub fn kind(self) -> ErrorKind {
        match self {
            Self::NotMember => ErrorKind::NotFound,
            Self::HasDevice => ErrorKind::Conflict,
            Self::OtherAccount | Self::NotTrusted => ErrorKind::Forbidden,
            Self::NotAnAdd | Self::NoRequest | Self::WrongCode | Self::Raised | Self::NotFresh => {
                ErrorKind::BadRequest
            }
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Self::OtherAccount => "this node approves only its own account's devices",
            Self::NotMember => "not found",
            Self::HasDevice => "the account already has a device in this org: approve from one of them",
            Self::NotAnAdd => "an approval adds a device",
            Self::NoRequest => "no device of this account waits to be added with this key",
            Self::WrongCode => "the device id is not the pairing code of the waiting key",
            Self::Raised => "the device asked to be added with a key kept less well than this approval says",
            Self::NotTrusted => "only a hardware device of this account, in an org whose root key is on this node, approves a first device",
            Self::NotFresh => "the approval is too old or too far ahead",
        }
    }
}

/// What the check is given: this node's account, the org the device goes to, the definitions of the orgs whose root
/// key is on this node, the open requests of the account, and the time.
pub struct FirstDeviceCheck<'a> {
    pub account: &'a Id,
    pub target: &'a OrgDefinition,
    pub rooted_here: &'a [&'a OrgDefinition],
    pub requests: &'a [DeviceRequestRecord],
    pub now: OffsetDateTime,
}

impl FirstDeviceCheck<'_> {
    /// The device to add, when the approval is one this node may sign a first device for with the account key.
    pub fn check(&self, approval: &Signed<DeviceChange>) -> std::result::Result<Device, Refused> {
        let change = &approval.body;
        if &change.account != self.account {
            return Err(Refused::OtherAccount);
        }
        let person = (change.org == self.target.org)
            .then(|| self.target.member(self.account))
            .flatten()
            .ok_or(Refused::NotMember)?;
        if !person.devices.is_empty() {
            return Err(Refused::HasDevice);
        }
        let DeviceOp::Add { device } = &change.op else {
            return Err(Refused::NotAnAdd);
        };
        let asked = self
            .requests
            .iter()
            .find(|record| record.guest.is_none() && record.public_key == device.public_key)
            .ok_or(Refused::NoRequest)?;
        if device.id != device.public_key.device_id() {
            return Err(Refused::WrongCode);
        }
        if device.custody().rank() > asked.custody.unwrap_or(Custody::File).rank() {
            return Err(Refused::Raised);
        }
        if !self.is_trusted(approval) {
            return Err(Refused::NotTrusted);
        }
        if !is_fresh_at(change.at.as_str(), self.now) {
            return Err(Refused::NotFresh);
        }
        Ok((**device).clone())
    }

    /// Whether a hardware device of the account, listed in an org whose root key is on this node, signed it. The target
    /// org lists none of the account's devices (checked before), so the approver is always another org's.
    fn is_trusted(&self, approval: &Signed<DeviceChange>) -> bool {
        self.rooted_here
            .iter()
            .filter_map(|org| org.member(self.account))
            .flat_map(|person| person.devices.iter())
            .filter(|device| device.id == approval.signer && device.custody() == Custody::Hardware)
            .any(|device| approval.verify(Kind::Device, &device.public_key))
    }
}

/// Approves the account's first device in `approval.body.org` from one of its hardware devices in an org whose root
/// key is on this node: checks it (`FirstDeviceCheck`), then signs the add with the account key and has the org's
/// root write it, as `agency device-add` does.
pub async fn approve_first_device(
    node: &Node,
    approval: Signed<DeviceChange>,
) -> Result<DeviceChangeResult> {
    let account = node.account();
    let org = approval.body.org.clone();
    let refused = |why: Refused| Error::new(why.kind(), why.words());
    let target = node
        .store()
        .load_org(&org)
        .ok_or_else(|| refused(Refused::NotMember))?;
    let orgs = node.store().read_orgs()?;
    let rooted_here: Vec<&OrgDefinition> = orgs
        .iter()
        .filter(|doc| holds_root(node, doc))
        .map(|doc| &doc.body)
        .collect();
    let requests = open_requests(node, &None)?;
    let check = FirstDeviceCheck {
        account: &account,
        target: &target.body,
        rooted_here: &rooted_here,
        requests: &requests,
        now: node.now(),
    };
    let device = check.check(&approval).map_err(refused)?;
    let label = requests
        .iter()
        .find(|record| record.public_key == device.public_key)
        .map_or_else(|| device.label.clone(), |record| record.label.clone());
    let signed = add_change(
        node,
        &org,
        &label,
        &device.public_key,
        device.custody,
        account,
        node.key(),
    )?;
    submit_device_change(node, signed).await
}

/// Whether this node can be shown to hold `doc`'s root key now: its own key, or one its root key store answers it keeps.
/// A store that cannot answer (a locked keychain) counts as not holding it, so a first device is never approved on a
/// root key that may be elsewhere.
fn holds_root(node: &Node, doc: &SignedOrg) -> bool {
    let root = &doc.body.root;
    root.account == node.account()
        && (root.public_key == node.key().public()
            || node.root_keys().holds(&doc.body.org, &root.public_key))
}

#[cfg(test)]
mod tests;
