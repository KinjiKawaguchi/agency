use super::lenient::{only_true, or_nothing};
use super::{AgentState, TalkWith};
use crate::{Error, Result};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// Where a message the node took is.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MessageState {
    /// The node holds it, and the agent's session does not have it yet.
    Queued,
    /// The agent's session has it (never "read").
    Delivered,
    /// It did not reach the session within an hour, and never will.
    Expired,
    /// The team's node or its runtime refused it; the entry's `reason` says why.
    Refused,
    /// A state of a later release.
    #[serde(other)]
    Unknown,
}

/// An entry of a conversation, oldest first.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Entry {
    /// The account's message, with the words this node kept of what its device signed.
    #[serde(rename_all = "camelCase")]
    Message {
        id: String,
        at: String,
        text: String,
        state: MessageState,
        /// Why it was refused, in the node's own words.
        #[serde(default)]
        reason: Option<String>,
    },
    /// The agent's reply. `is_written_again`: it wrote it after a held reply answered one of the messages.
    #[serde(rename_all = "camelCase")]
    Reply {
        id: String,
        at: String,
        text: String,
        in_reply_to: Vec<String>,
        #[serde(default, deserialize_with = "only_true")]
        is_written_again: bool,
    },
    /// A reply held back: its words were never kept.
    #[serde(rename_all = "camelCase")]
    Held {
        id: String,
        at: String,
        in_reply_to: Vec<String>,
    },
}

impl Entry {
    pub fn id(&self) -> &str {
        match self {
            Self::Message { id, .. } | Self::Reply { id, .. } | Self::Held { id, .. } => id,
        }
    }

    fn is_whole(&self) -> bool {
        let filled = |text: &str| !text.is_empty();
        match self {
            Self::Message {
                id,
                at,
                text,
                reason,
                ..
            } => filled(id) && filled(at) && filled(text) && reason.as_deref().is_none_or(filled),
            Self::Reply {
                id,
                at,
                text,
                in_reply_to,
                ..
            } => {
                filled(id) && filled(at) && filled(text) && in_reply_to.iter().all(|id| filled(id))
            }
            Self::Held {
                id,
                at,
                in_reply_to,
            } => filled(id) && filled(at) && in_reply_to.iter().all(|id| filled(id)),
        }
    }
}

/// The account's conversation with one agent.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub org: String,
    pub team: String,
    pub team_label: String,
    pub talk_with: TalkWith,
    pub label: String,
    #[serde(default, deserialize_with = "or_nothing")]
    pub state: Option<AgentState>,
    /// When the home node last read the conversation. Left out until it has: the screen then says it is being read,
    /// never "no messages".
    #[serde(default)]
    pub read_at: Option<String>,
    pub is_awaiting_reply: bool,
    /// The node stopped asking the agent for a reply to the latest message: the message will not be answered. A
    /// screen says so from this field and never counts held replies itself.
    #[serde(default, deserialize_with = "only_true")]
    pub has_stopped_asking: bool,
    #[serde(deserialize_with = "known_entries")]
    pub entries: Vec<Entry>,
}

const KNOWN_KINDS: [&str; 3] = ["message", "reply", "held"];

/// The entries of a kind this app knows: one of a kind it does not is left out, and one of a known kind that is not
/// whole fails the answer.
fn known_entries<'de, D: Deserializer<'de>>(from: D) -> std::result::Result<Vec<Entry>, D::Error> {
    use serde::de::Error as _;
    Vec::<Value>::deserialize(from)?
        .into_iter()
        .filter(|entry| {
            entry
                .get("kind")
                .and_then(Value::as_str)
                .is_some_and(|kind| KNOWN_KINDS.contains(&kind))
        })
        .map(|entry| serde_json::from_value::<Entry>(entry).map_err(D::Error::custom))
        .collect()
}

impl Conversation {
    /// Reads the answer for the conversation asked for: one that names another org, team or agent is not the answer.
    pub(crate) fn read(answer: Value, org: &str, team: &str, target: &TalkWith) -> Result<Self> {
        let conversation: Self =
            serde_json::from_value(answer).map_err(|_| Error::InvalidResponse)?;
        let is_asked = conversation.org == org
            && conversation.team == team
            && &conversation.talk_with == target;
        let is_whole = !conversation.team_label.is_empty()
            && !conversation.label.is_empty()
            && conversation
                .read_at
                .as_deref()
                .is_none_or(|at| !at.is_empty())
            && conversation.entries.iter().all(Entry::is_whole);
        if is_asked && is_whole {
            Ok(conversation)
        } else {
            Err(Error::InvalidResponse)
        }
    }
}
