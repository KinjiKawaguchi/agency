//! The wire of an approval of a draft (docs/protocol.md, "An approval from the owner's device", its routes): what a client
//! sends for the root's node to word and weigh a draft, what the node answers before a device signs, and what it answers
//! once it signed the draft as the next version.
use super::{DraftPresence, RootApproval};
use crate::ids::Id;
use crate::keys::PublicKey;
use crate::org::{Custody, OrgDefinition};
use crate::signed::Signed;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a client makes a draft from (`GET /api/orgs/<org>/draft`): the newest version's body exactly as it was signed,
/// in the shape it was written in (`GET /api/orgs/<org>` shows an org written in units as departments and teams), and
/// the digest the draft names as its `prev`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DraftBase {
    pub definition: OrgDefinition,
    pub digest: String,
    /// Where the owner allows the draft, when the root key asks for presence on its machine's screen. Given only to a
    /// client that said it can wait for it (`?presence=screen`): any other is refused there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub presence: Option<DraftPresence>,
}

/// The root's node's answer to a draft (`POST /api/orgs/<org>/draft`): what an approval of it must name, the node's words
/// for the difference, one change to a line, and the least custody of the device that may approve it. Whatever carries
/// it may change it: a field changed only makes the approval one the node refuses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DraftApprovalTerms {
    pub org: Id,
    pub root: PublicKey,
    pub account: Id,
    /// The number of the newest version, which the draft follows.
    #[ts(type = "number")]
    pub after: u64,
    pub after_digest: String,
    /// `draft_digest` of the draft as it was sent.
    pub draft: String,
    /// The node's words for the difference from the newest version to the draft, in their order: what the owner's screen
    /// shows before the device signs, and what `words_digest` is of.
    pub words: Vec<String>,
    /// The least custody of the device that may approve the draft (`approval_custody_needed`), for the client to offer it
    /// only on such a device. The node decides again when the approval comes.
    pub custody: Custody,
    /// Where the owner allows the draft, when the root key asks for presence on its machine's screen. Given only to a
    /// client that said it can wait for it (`?presence=screen`): any other is refused there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub presence: Option<DraftPresence>,
}

/// A draft and a device's approval of it (`POST /api/orgs/<org>/draft/approve`). The node words the draft again from the
/// newest version and the body sent, and takes the approval only when it names that body and those words.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DraftApproval {
    pub draft: OrgDefinition,
    pub approval: Signed<RootApproval>,
}

/// The answer to an approval of a draft the root's node took: the version it signed the draft as.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DraftApproved {
    pub org: Id,
    #[ts(type = "number")]
    pub version: u64,
}
