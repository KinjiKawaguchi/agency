//! What a team's runtime says became of the messages to its agents, and the agents' replies: the answer of the
//! optional op `conversation` of agency-runtime/1 (docs/protocol.md, "agency-runtime/1"). It is text a runtime
//! wrote, so the node checks every answer (`ConversationFeed::check`) before it keeps any of it.
use crate::clock;
use crate::ids::{EnvelopeId, Id};
use crate::message::{is_conversation_text, is_entry_id, is_talk_with, MAX_TEXT};
use crate::org::SignedOrg;
use crate::signed::Signed;
use crate::timestamp::Timestamp;
use crate::Message;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use ts_rs::TS;

/// The optional operation name of `RuntimeCall::Message` in `Describe::ops`.
pub const MESSAGE_OP: &str = "message";
/// The optional operation name of `RuntimeCall::Conversation` in `Describe::ops`.
pub const CONVERSATION_OP: &str = "conversation";
/// The most entries one `conversation` answer holds.
pub const MAX_FEED_LIMIT: u32 = 500;
/// The longest a runtime may hold a `conversation` answer for an entry to come, inside the node's 20 seconds.
pub const MAX_WAIT_SECONDS: u32 = 15;
/// The most messages one reply answers.
pub const MAX_ANSWERED: usize = 20;
/// The most characters of a feed's cursor.
pub const MAX_CURSOR: usize = 128;
/// The longest reason word a `refused` entry carries.
pub const MAX_REASON_WORD: usize = 32;

/// The input of `message`: the message as the member's device signed it, the org definition version the team's
/// node holds (the latest one the root signed), and the node's names for the writer. The runtime checks the
/// signature itself against that version, under the root key pinned in its own configuration; the node's names
/// only label what it checked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RuntimeMessage {
    pub signed: Signed<Message>,
    pub definition: SignedOrg,
    /// The member who wrote it.
    pub by: Id,
    /// The writer as a participant of this team: their key in the hosted team's `people`, or `owner`.
    pub by_participant: String,
    /// The writer's label, from the org definition the root signed.
    pub by_label: String,
    /// When the runtime must have put the message into the agent's session, or report that it did not.
    pub expires_at: Timestamp,
}

/// Its fields are all compared exactly (no float), so equality is total, as `RuntimeCall` needs.
impl Eq for RuntimeMessage {}

/// The org definition the node hands the runtime with `view`: the latest version the root signed, as this node
/// holds it. A harness keeps it when its pinned root key signed it, so that it can read the org (the agents of its
/// unit) without a message having passed. It is the same document `RuntimeMessage::definition` carries, passed
/// with every `view`; when the definition grows past 100 KB, pass it only when its version changes (agency#2834).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(transparent)]
#[ts(export)]
pub struct HandedDefinition(pub SignedOrg);

/// Compared exactly (no float in a signed document that is compared as bytes), so equality is total, as `RuntimeCall` needs.
impl Eq for HandedDefinition {}

/// What a runtime says became of a message, or what an agent wrote back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ConversationEntryKind {
    /// The message is in the agent's session: handed to its hook or its wake, at most once (never "read").
    Delivered,
    /// The message did not reach the session before it expired, and never will.
    Expired,
    /// The message was taken and then refused before it reached the session (the runtime's own check, which may come
    /// after it took the message), and never will: `refusedBecause` may say why in one word.
    Refused,
    /// The agent's reply to the messages it answers.
    Reply,
    /// A reply that looked as if it held a secret, held back: its text is not in the feed or anywhere else.
    Held,
    /// A kind this node does not know: left out, so that a runtime may add one before the node knows it.
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct ConversationEntry {
    /// 1 to 64 characters of `a-z`, `0-9` and `-`, unique and stable.
    pub id: String,
    pub at: Timestamp,
    pub kind: ConversationEntryKind,
    /// The member the entry is about: the writer of the message, or of the messages a reply answers.
    pub member: Id,
    /// The agent: its `talkWith`.
    pub participant: String,
    /// The message a `delivered`, an `expired` or a `refused` entry is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<EnvelopeId>,
    /// The messages a `reply` or a `held` entry answers: 1 to 20.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub in_reply_to: Vec<EnvelopeId>,
    /// A reply's text, and only a reply's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Why a `refused` entry's message was refused, and only a refused one's: one word of 1 to 32 letters `a-z`. A reader
    /// keeps only a word it knows (docs/protocol.md, "agency-runtime/1") and shows its own words for it, never this text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused_because: Option<String>,
}

/// The answer of `conversation`: the entries after the cursor the node sent, oldest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConversationFeed {
    pub org: Id,
    pub team: Id,
    pub entries: Vec<ConversationEntry>,
    /// What the node sends back as `after` for the entries after these.
    pub cursor: String,
    /// `limit` cut the list: there are more entries, and the node asks again at once.
    pub truncated: bool,
}

impl ConversationFeed {
    /// Checks an answer of the runtime, or of a team's node, before any of it is kept: that it is the team's, at most
    /// `limit` entries, each well formed, in order, with ids unique. An answer that fails is dropped whole.
    pub fn check(&self, org: &Id, team: &Id, limit: u32) -> Result<(), String> {
        if &self.org != org || &self.team != team {
            return Err("the feed is another team's".into());
        }
        if self.entries.len() > limit.min(MAX_FEED_LIMIT) as usize {
            return Err("more entries than the limit".into());
        }
        if !is_cursor(&self.cursor) {
            return Err("malformed cursor".into());
        }
        let mut ids = HashSet::new();
        let mut previous = None;
        for entry in &self.entries {
            entry.check()?;
            if !ids.insert(entry.id.as_str()) {
                return Err(format!("entry {} twice", entry.id));
            }
            let at = clock::parse(entry.at.as_str()).ok_or("an entry has a malformed time")?;
            if previous.is_some_and(|before| at < before) {
                return Err("entries out of order".into());
            }
            previous = Some(at);
        }
        Ok(())
    }

    /// The entries of a kind this node knows, in order: one of a kind it does not know is left out.
    pub fn known_entries(&self) -> impl Iterator<Item = &ConversationEntry> {
        self.entries
            .iter()
            .filter(|entry| entry.kind != ConversationEntryKind::Unknown)
    }
}

impl ConversationEntry {
    fn check(&self) -> Result<(), String> {
        if !is_entry_id(&self.id) {
            return Err("malformed entry id".into());
        }
        if !is_talk_with(&self.participant) {
            return Err(format!("entry {}: malformed agent", self.id));
        }
        let answered = (1..=MAX_ANSWERED).contains(&self.in_reply_to.len());
        let names_message =
            self.message.is_some() && self.in_reply_to.is_empty() && self.text.is_none();
        let is_refused = self.kind == ConversationEntryKind::Refused;
        if self.refused_because.is_some() && !is_refused {
            return Err(format!("entry {}: a reason on a {:?}", self.id, self.kind));
        }
        let is_well_formed = match self.kind {
            ConversationEntryKind::Delivered | ConversationEntryKind::Expired => names_message,
            ConversationEntryKind::Refused => {
                names_message && self.refused_because.as_deref().is_none_or(is_reason_word)
            }
            ConversationEntryKind::Reply => {
                answered
                    && self.message.is_none()
                    && self
                        .text
                        .as_deref()
                        .is_some_and(|text| is_conversation_text(text, MAX_TEXT))
            }
            ConversationEntryKind::Held => {
                answered && self.message.is_none() && self.text.is_none()
            }
            ConversationEntryKind::Unknown => true,
        };
        if is_well_formed {
            Ok(())
        } else {
            Err(format!("entry {}: malformed {:?}", self.id, self.kind))
        }
    }
}

/// A refusal's reason as a feed says it: 1 to 32 letters `a-z`, a word and never a sentence.
fn is_reason_word(raw: &str) -> bool {
    (1..=MAX_REASON_WORD).contains(&raw.len()) && raw.bytes().all(|b| b.is_ascii_lowercase())
}

/// A feed's cursor: 1 to 128 characters of ASCII letters, digits, `-` and `_`, opaque to the node.
pub fn is_cursor(raw: &str) -> bool {
    (1..=MAX_CURSOR).contains(&raw.len())
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
