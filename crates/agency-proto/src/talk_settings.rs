//! What a team's runtime says of its own setting for messages to its agents (the harness's `runtime.talk`), for
//! `agency talk-check` (agency#949). It is read-only and holds no secret: `rootKey` is the public key the harness pins.
use crate::ids::Id;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The optional runtime operation that answers with a `TalkSettingsReport`, listed in `Describe::ops`.
pub const TALK_SETTINGS_OP: &str = "talkSettings";

/// The runtime's `runtime.talk`, as it reads it. A field the section does not set is left out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TalkSettingsReport {
    pub enabled: bool,
    /// The org's root public key the runtime checks a message's definition against, as text (Ed25519, base64).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub root_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub owner: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub org: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub team: Option<Id>,
    /// The custodies the runtime takes a message from, as it names them.
    #[serde(default)]
    pub custody: Vec<String>,
    /// The files and directories the runtime keeps messages and its socket in, for the node on the same machine to
    /// check that only their owner reaches them.
    #[serde(default)]
    pub paths: Vec<TalkPath>,
}

/// One of the runtime's files or directories.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TalkPath {
    /// What it is, in the runtime's words (`state`, `talk`, `config`, `socket`, `socketDir`, and `writes`: where it keeps the
    /// record of each `writeId`, a directory kept at 0700 that a harness before `writeId` does not report).
    pub what: String,
    pub path: String,
    pub kind: TalkPathKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TalkPathKind {
    /// Kept at 0700.
    Dir,
    /// Kept at 0600.
    File,
    /// Kept at 0600.
    Socket,
}
