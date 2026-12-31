//! An owner device's approval of one draft of the org's next version (docs/protocol.md, "An approval from the owner's
//! device"). The root key stays on the root's node: one of the owner's devices signs an approval that names exactly one
//! draft, and the root's node signs that draft with the root key only after `check_root_approval` takes the approval.
//! The chain is unchanged: it holds root-signed versions only, so no other node checks an approval.
//!
//! The approval binds the org, the root's public key, the root's account, the approving device, the version the
//! draft follows (number and digest), the digest of the draft's body, the digest of the node's words for the
//! difference, when it was made, when it ends, and a one-time id. Its kind line is its own (`Kind::RootApproval`), so a
//! signature for any other kind is no approval and an approval is no signature for any other kind.
use crate::canonical::canonical_of;
use crate::clock;
use crate::ids::Id;
use crate::keys::PublicKey;
use crate::org::{Device, OrgDefinition, SignedOrg};
use crate::signed::{Kind, Signed};
use crate::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

mod browser_rows;
mod custody;
mod draft;
mod exceptions;
mod past;
mod presence;
mod words;
pub use browser_rows::asks_the_past;
pub use custody::{approval_custody_needed, NeverApproved};
pub use draft::{DraftApproval, DraftApprovalTerms, DraftApproved, DraftBase};
pub use past::OrgPast;
pub use presence::{
    draft_code, draft_prompt_words, draft_words_by_custody, DraftAsked, DraftAskedState,
    DraftPresence, DraftPromptWords, PROMPT_LINE_CHARS,
};
pub use words::draft_words;

/// The longest an approval lives: from `at` to `ends`, checked on the node's clock.
pub const MOST_APPROVAL_SECONDS: i64 = 10 * 60;

/// How far ahead of the node's clock an approval's `at` may be (the clocks of a phone and a node differ).
pub const APPROVAL_SKEW_SECONDS: i64 = 60;

/// What the owner's device signs: an approval of one draft, as the root's node holds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct RootApproval {
    pub org: Id,
    /// The org's root key: the approval is good for no other chain.
    pub root: PublicKey,
    /// The root's account: the device must be one of its devices.
    pub account: Id,
    /// The approving device's id, as the definition lists it under `account`. The signed document's `signer` too.
    pub device: Id,
    /// The number of the version the draft follows: the newest when it was approved.
    #[ts(type = "number")]
    pub after: u64,
    /// The digest of that version (`Signed::digest`).
    pub after_digest: String,
    /// The digest of the draft's body (`draft_digest`).
    pub draft: String,
    /// The digest of the node's words for the difference (`words_digest`).
    pub words: String,
    /// 16 random bytes as 32 lowercase hex characters: an approval is taken once.
    pub once: String,
    /// When it was made.
    pub at: Timestamp,
    /// When it ends: after `at`, and at most `MOST_APPROVAL_SECONDS` after it.
    pub ends: Timestamp,
}

/// The digest of a draft's body: hex SHA-256 of its canonical JSON. `None` when it cannot be written as canonical JSON.
pub fn draft_digest(draft: &OrgDefinition) -> Option<String> {
    canonical_of(draft)
        .ok()
        .map(|text| crate::digest::sha256_hex(text.as_bytes()))
}

/// The digest of the node's words for a difference, one change to a line, as the owner's screen shows them: hex SHA-256
/// of the canonical JSON of the list, in its order.
pub fn words_digest(words: &[String]) -> String {
    let text = canonical_of(&words).unwrap_or_default();
    crate::digest::sha256_hex(text.as_bytes())
}

/// Whether `once` is 32 lowercase hex characters.
pub fn is_once(once: &str) -> bool {
    once.len() == 32 && once.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// What a draft is, as the root's node holds it: what an approval must name besides the org's chain.
#[derive(Clone, Copy, Debug)]
pub struct HeldDraft<'a> {
    /// `draft_digest` of the draft's body.
    pub draft: &'a str,
    /// `words_digest` of the node's words for it.
    pub words: &'a str,
}

/// Takes an approval of `held` against `newest`, the newest version the root's node keeps, at `now`: answers the
/// approving device, whose custody the caller compares with what the draft needs (`approval_custody_needed`). The
/// caller also records `once` as used before it publishes, and refuses one it has seen.
///
/// Refused: an approval for another org, another root key or another account; for another version than the newest, by
/// number or digest; for another draft or other words; one whose `signer` is not the device it names; one by a device
/// the newest does not list under the root's account (a device the draft adds included), or whose key is revoked; one whose
/// signature does not verify for the approval kind over exactly its body; one not yet made, ended, or living longer
/// than `MOST_APPROVAL_SECONDS`; and one whose `once` is not 32 lowercase hex characters.
pub fn check_root_approval<'a>(
    newest: &'a SignedOrg,
    held: HeldDraft<'_>,
    signed: &Signed<RootApproval>,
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
    if approval.draft != held.draft || approval.words != held.words {
        return Err("the approval is for another draft".into());
    }
    let device = approving_device(current, signed)?;
    check_time(approval, now)?;
    if !is_once(&approval.once) {
        return Err("the approval's one-time id is malformed".into());
    }
    Ok(device)
}

/// The device that signed `signed`: the one it names, as its `signer` too, listed in `current` under the root's account,
/// whose key `current` does not revoke and verifies the approval kind over exactly the body. The account key and the root
/// key are no device, and a device a draft adds is not in `current`, so none of them approves.
pub(crate) fn approving_device<'a>(
    current: &'a OrgDefinition,
    signed: &Signed<RootApproval>,
) -> Result<&'a Device, String> {
    let device = listed_approver(current, &signed.body.device, &signed.signer)?;
    if !signed.verify(Kind::RootApproval, &device.public_key) {
        return Err("the signature of the approval does not match".into());
    }
    Ok(device)
}

/// The device an approval names as `named`, when it is also the document's `signer`, `current` lists it under the root's
/// account, and does not revoke its key. Shared by every kind of approval (`held_approval` too); the signature is the
/// caller's to check, with its own kind line.
pub(crate) fn listed_approver<'a>(
    current: &'a OrgDefinition,
    named: &Id,
    signer: &Id,
) -> Result<&'a Device, String> {
    if signer != named {
        return Err("the approval is signed by another device than it names".into());
    }
    let (_, device) = current
        .device(&current.root.account, named)
        .ok_or("the approval is not signed by a device of the root's account")?;
    if is_revoked(current, &device.public_key) {
        return Err("the approving device's key is revoked".into());
    }
    Ok(device)
}

/// Whether `current` revokes `key`.
pub(crate) fn is_revoked(current: &OrgDefinition, key: &PublicKey) -> bool {
    current.revoked.contains(key)
}

/// Made no further ahead than the skew, not ended, and living at most `MOST_APPROVAL_SECONDS`.
pub(crate) fn check_time(approval: &RootApproval, now: time::OffsetDateTime) -> Result<(), String> {
    check_times(&approval.at, &approval.ends, now)
}

/// `check_time` over the two times of any kind of approval.
pub(crate) fn check_times(
    at: &Timestamp,
    ends: &Timestamp,
    now: time::OffsetDateTime,
) -> Result<(), String> {
    let (Some(at), Some(ends)) = (clock::parse(at.as_str()), clock::parse(ends.as_str())) else {
        return Err("the approval's times do not read".into());
    };
    if (at - now).whole_seconds() > APPROVAL_SKEW_SECONDS {
        return Err("the approval is made ahead of the node's clock".into());
    }
    if ends <= now {
        return Err("the approval has ended".into());
    }
    let life = (ends - at).whole_seconds();
    if life <= 0 || life > MOST_APPROVAL_SECONDS {
        return Err("the approval lives longer than an approval may".into());
    }
    Ok(())
}

/// The exact bytes a device signs for `approval`: its kind line and canonical JSON (the first of two phases, for a key
/// that asks its owner first).
pub fn approval_signing_text(approval: &RootApproval) -> serde_json::Result<Vec<u8>> {
    Signed::signing_text(Kind::RootApproval, approval)
}

#[cfg(test)]
mod browser_properties;
#[cfg(test)]
mod browser_tests;
#[cfg(test)]
mod tests;
