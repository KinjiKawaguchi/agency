//! The node's journal of the device changes it refuses or holds (agency#2388): one line for each, so that the owner of the
//! node can find out afterwards why an approval of a device did not go through, in the words its sender got.
//!
//! A line names the change by its ids alone: the org, the account, the device added, removed or renamed, and the device (or
//! account) that signed it. Ids are lowercase letters, digits and `-` (`Id::parse`), so a line holds no key, no
//! signature, no label and nothing a sender wrote freely. A refusal that tells its caller only "not found" (see
//! `unseen`) is not written here: the federation route logs it with its reason, at most so many a minute, since anyone
//! can send one.
use crate::error::Error;
use crate::node::Node;
use agency_proto::{DeviceChange, DeviceOp, Signed};

/// The journal's event of these lines.
pub const EVENT: &str = "device-change";

/// What a line says of a change: "an add of device <id> for <account> in <org>, signed by <signer>".
pub(crate) fn named(signed: &Signed<DeviceChange>) -> String {
    let change = &signed.body;
    let (op, device) = match &change.op {
        DeviceOp::Add { device } => ("an add", &device.id),
        DeviceOp::Remove { device } => ("a removal", device),
        DeviceOp::Rename { device, .. } => ("a rename", device),
    };
    format!(
        "{op} of device {device} for {} in {}, signed by {}",
        change.account, change.org, signed.signer
    )
}

/// The line of a refused change, with the words its sender was answered with.
pub fn refused_line(named: &str, reason: &str) -> String {
    format!("refused {named}: {reason}")
}

/// The line of a change held for the root's presence, with why it is held.
pub fn held_line(named: &str, why: &str) -> String {
    format!("held {named} for the owner's presence: {why}")
}

/// Writes the refusal of the change `named` names, unless it is one the federation route logs (`unseen`).
pub(crate) fn note_refused(node: &Node, named: &str, error: &Error) {
    if error.reason.is_some() {
        return;
    }
    node.journal()
        .warn(EVENT, &refused_line(named, &error.message));
}

/// Writes that the change `named` names is held, and why.
pub(crate) fn note_held(node: &Node, named: &str, why: &str) {
    node.journal().info(EVENT, &held_line(named, why));
}
