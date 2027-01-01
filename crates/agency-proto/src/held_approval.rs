//! An owner device's approval of one change the root's node holds for the owner (docs/protocol.md, "An approval of a
//! held change"). The root key stays on the root's node: one of the owner's devices signs an approval that names exactly
//! one held change, by its handle and by the digest of its fields, and the root's node signs that change with the root
//! key only after `check_held_approval` takes the approval and the device's custody meets `rank_needed`. The chain is
//! unchanged: it holds root-signed versions only, so no other node checks an approval.
//!
//! The device digests the fields it shows (`held_change_digest`), never a digest it is handed, so that what it approves is
//! what it showed. The root's node computes the same digest from the change as it holds it, and compares.
//!
//! Its kind line is its own (`Kind::HeldApproval`), apart from an approval of a draft (`Kind::RootApproval`), a decision
//! and every other kind: a signature for one is never a signature for another.
use crate::canonical::canonical;
use crate::ids::Id;
use crate::keys::PublicKey;
use crate::org::{Custody, Device, OrgDefinition, SignedOrg};
use crate::root_approval::{check_times, is_once, listed_approver};
use crate::root_change::{RootChangeKind, RootChangeRef};
use crate::signed::{Kind, Signed};
use crate::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What the owner's device signs: an approval of one held change, as the root's node holds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct HeldApproval {
    pub org: Id,
    /// The org's root key: the approval is good for no other chain.
    pub root: PublicKey,
    /// The root's account: the device must be one of its devices.
    pub account: Id,
    /// The approving device's id, as the definition lists it under `account`. The signed document's `signer` too.
    pub device: Id,
    /// The held change's handle (`RootChangeRef::id`).
    pub handle: String,
    /// The digest of the held change's fields (`held_change_digest`), computed by the device from what it showed.
    pub change: String,
    /// The number of the newest version when it was approved: the change is signed as the version after it.
    #[ts(type = "number")]
    pub after: u64,
    /// The digest of that version (`Signed::digest`).
    pub after_digest: String,
    /// 16 random bytes as 32 lowercase hex characters: an approval is taken once.
    pub once: String,
    /// When it was made.
    pub at: Timestamp,
    /// When it ends: after `at`, and at most `root_approval::MOST_APPROVAL_SECONDS` after it.
    pub ends: Timestamp,
}

/// What a client reads before it asks a device to approve a held change (`GET
/// /api/orgs/<org>/root-changes/<id>/approval`): the org's root, the newest version, and the change as the root's node
/// holds it. Whatever carries it may change it: a field changed only makes the approval one the node refuses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct HeldApprovalTerms {
    pub org: Id,
    pub root: PublicKey,
    pub account: Id,
    #[ts(type = "number")]
    pub after: u64,
    pub after_digest: String,
    /// The least custody of the device that may approve it (`rank_needed`), for the client to offer it only on such a
    /// device. The node decides again when the approval comes.
    pub custody: Custody,
    pub change: RootChangeRef,
}

/// The answer to an approval the root's node took: the version it signed the change in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct HeldApproved {
    pub org: Id,
    #[ts(type = "number")]
    pub version: u64,
}

/// A held change the root's node signed on a device's approval, as `/api/me` gives it to the owner (`rootApprovals`), so
/// that every other device of the owner sees what was signed and on which device's word.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HeldApprovalUsed {
    pub org: Id,
    /// The held change's handle.
    pub id: String,
    /// The device whose approval it was signed on.
    pub device: Id,
    #[ts(type = "number")]
    pub version: u64,
    pub kind: RootChangeKind,
    /// What it changed, in the node's English words.
    pub what: String,
}

/// The fields of a held change that an approval binds: the change as `/api/me` gives it (`RootChangeRef`), without its
/// English words (`what`), which a client shows only for a kind it does not know and which is never approvable, without
/// the fields of its lines (`changeDetails`), whose change no device approves (`rank_needed`), and without when it came
/// (`receivedAt`), which changes nothing. Canonical JSON (`canonical`), so a client and the node write the same bytes
/// from the same fields.
pub fn held_change_text(change: &RootChangeRef) -> serde_json::Result<String> {
    let mut value = serde_json::to_value(change)?;
    if let Some(fields) = value.as_object_mut() {
        fields.remove("what");
        fields.remove("changeDetails");
        fields.remove("receivedAt");
    }
    Ok(canonical(&value))
}

/// The digest an approval names: hex SHA-256 of `held_change_text`. `None` when the change cannot be written.
pub fn held_change_digest(change: &RootChangeRef) -> Option<String> {
    held_change_text(change)
        .ok()
        .map(|text| crate::digest::sha256_hex(text.as_bytes()))
}

/// The least custody of the device that may approve `held`, by its kind, on the definition `current` (the newest the
/// root's node keeps); `None` for a kind no device approves. This is the node's table, read from the change as the
/// node holds it, never from what a client names:
///
/// - Never: a version an agent signed with a unit's key (`unitChange`), every kind not listed here, and a change of any
///   kind that carries fields its digest leaves out (`changeDetails`): an approval would not bind them.
/// - `Hardware`: a join (`addMember`), a seat's claim (`claimSeat`), a device added (`addDevice`), and letting browsers
///   write to a team's agents (`setTalkCustody` with `browser`): each puts a key in the org or lets more keys sign.
/// - At least the custody of the device it touches, and never below `Browser`: removing or renaming a device (the device
///   change's own rule, `custody_needs_presence`, applied to the approver), `Hardware` for a device the definition does
///   not list.
/// - `Browser`: an aim, a unit's target, a unit's weekly budget, and taking browsers out of who may write.
/// - `None`: a version a unit's agent signed, and a new KPI (`addKpi`), both signed at the node only.
///
/// The root's node also asks what the version itself needs (`root_approval::approval_custody_needed` over the body it is
/// about to sign), and takes the higher of the two: a budget raised or taken away needs the hardware there.
pub fn rank_needed(current: &OrgDefinition, held: &RootChangeRef) -> Option<Custody> {
    if held.change_details.is_some() {
        return None;
    }
    Some(match rule(held.kind)? {
        Rule::AtLeast(custody) => custody,
        Rule::TouchedDevice => {
            touched_device(current, held).map_or(Custody::Hardware, at_least_browser)
        }
        Rule::Talk => {
            if lets_browsers_write(held) {
                Custody::Hardware
            } else {
                Custody::Browser
            }
        }
    })
}

/// Whether every device is refused on the kind alone, before considering custody.
pub fn requires_terminal(kind: RootChangeKind) -> bool {
    rule(kind).is_none()
}

enum Rule {
    AtLeast(Custody),
    TouchedDevice,
    Talk,
}

fn rule(kind: RootChangeKind) -> Option<Rule> {
    match kind {
        RootChangeKind::UnitChange | RootChangeKind::AddKpi => None,
        RootChangeKind::AddMember | RootChangeKind::ClaimSeat | RootChangeKind::AddDevice => {
            Some(Rule::AtLeast(Custody::Hardware))
        }
        RootChangeKind::RemoveDevice | RootChangeKind::RenameDevice => Some(Rule::TouchedDevice),
        RootChangeKind::SetTalkCustody => Some(Rule::Talk),
        RootChangeKind::SetAim
        | RootChangeKind::ClearAim
        | RootChangeKind::SetTarget
        | RootChangeKind::ClearTarget
        | RootChangeKind::SetUnitBudget
        | RootChangeKind::ClearUnitBudget => Some(Rule::AtLeast(Custody::Browser)),
    }
}

/// The custody of the device a removal or a rename touches, as `current` lists it under the member.
fn touched_device(current: &OrgDefinition, held: &RootChangeRef) -> Option<Custody> {
    let device = held.device.as_ref()?;
    current
        .device(&held.member, device)
        .map(|(_, listed)| listed.custody())
}

/// Whether a `setTalkCustody` lets browsers write: it names `browser`, or names no list (which this node never holds,
/// and is read as the widest).
fn lets_browsers_write(held: &RootChangeRef) -> bool {
    held.custody
        .as_ref()
        .is_none_or(|custody| custody.contains(&Custody::Browser))
}

fn at_least_browser(custody: Custody) -> Custody {
    if custody.rank() >= Custody::Browser.rank() {
        custody
    } else {
        Custody::Browser
    }
}

/// Takes an approval of `held` against `newest`, the newest version the root's node keeps, at `now`: answers the
/// approving device, whose custody the caller compares with `rank_needed`. `held` is the change as the node holds it
/// (`PendingRootChange::as_ref_for_desk`), never as a client sent it. The caller also records `once` as used before it
/// publishes, and refuses one it has seen.
///
/// Refused: an approval for another org, another root key or another account; for another version than the newest, by
/// number or digest; for another handle, or for fields of the change other than the node's; one whose `signer` is not
/// the device it names; one by a device the newest does not list under the root's account, or whose key is revoked; one
/// whose signature does not verify for this kind over exactly its body; one not yet made, ended, or living longer than
/// an approval may; and one whose `once` is not 32 lowercase hex characters.
pub fn check_held_approval<'a>(
    newest: &'a SignedOrg,
    held: &RootChangeRef,
    signed: &Signed<HeldApproval>,
    now: time::OffsetDateTime,
) -> Result<&'a Device, String> {
    let approval = &signed.body;
    let current = &newest.body;
    if approval.org != current.org {
        return Err("the approval is for another org".into());
    }
    if approval.root != current.root.public_key || approval.account != current.root.account {
        return Err("the approval is for another root".into());
    }
    if approval.after != current.version || approval.after_digest != newest.digest() {
        return Err("the approval follows another version than the newest".into());
    }
    if held.org != approval.org {
        return Err("the approval is for a change of another org".into());
    }
    if approval.handle != held.id || Some(&approval.change) != held_change_digest(held).as_ref() {
        return Err("the approval is for another change".into());
    }
    let device = approving_held_device(current, signed)?;
    check_times(&approval.at, &approval.ends, now)?;
    if !is_once(&approval.once) {
        return Err("the approval's one-time id is malformed".into());
    }
    Ok(device)
}

/// The device that signed `signed`: listed and unrevoked under the root's account (`listed_approver`), and whose key
/// verifies this kind over exactly the body.
pub(crate) fn approving_held_device<'a>(
    current: &'a OrgDefinition,
    signed: &Signed<HeldApproval>,
) -> Result<&'a Device, String> {
    let device = listed_approver(current, &signed.body.device, &signed.signer)?;
    if !signed.verify(Kind::HeldApproval, &device.public_key) {
        return Err("the signature of the approval does not match".into());
    }
    Ok(device)
}

/// The exact bytes a device signs for `approval`: its kind line and canonical JSON (the first of two phases, for a key
/// that asks its owner first).
pub fn held_approval_signing_text(approval: &HeldApproval) -> serde_json::Result<Vec<u8>> {
    Signed::signing_text(Kind::HeldApproval, approval)
}

#[cfg(test)]
mod tests;
