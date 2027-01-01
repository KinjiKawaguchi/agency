//! What a client reads of its account's conversations with agents (docs/protocol.md, "Messages to agents"): the
//! agents it may talk to (`GET /api/conversations`) and one conversation (`GET /api/orgs/<org>/teams/<team>/
//! conversations/<talkWith>`). The home node works them out; a screen draws them and works nothing out. A value the
//! node does not know is left out, never stood in for: a state not read is no state, a conversation not read yet has
//! no `readAt`.
use crate::ids::{EnvelopeId, Id};
use crate::timestamp::Timestamp;
use crate::view::PersonState;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The agents the account may talk to, in every team it may write in, and the teams whose agents the node could not
/// read: a list with no agent says "no agent takes messages" only when `unavailable` is empty.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConversationList {
    /// Newest conversation first; agents with none after, in the order of their teams' views.
    pub agents: Vec<TalkableAgent>,
    pub unavailable: Vec<UnreadTeam>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
/// A team whose agents the node could not read now (its view failed, or it was not read yet).
pub struct UnreadTeam {
    pub org: Id,
    pub team: Id,
}

/// An agent of a team that its runtime offers (`talkWith`) and that the account may write to (the team's owner).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct TalkableAgent {
    pub org: Id,
    pub team: Id,
    pub team_label: String,
    /// The target a message names, and the conversation's key in its route.
    pub talk_with: String,
    pub label: String,
    /// What the team's runtime says the agent is doing; left out when it says nothing or has not been read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<PersonState>,
    /// The org's agent (`agents[]` of a definition in units) this participant is, when the team's node names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub org_agent: Option<Id>,
    /// The conversation's last entry, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<LastEntry>,
    /// A message of the account's was delivered, or waits, and no reply has come after it.
    pub is_awaiting_reply: bool,
    /// How many of the agent's replies (those held back included) the account has not read: the replies after the
    /// conversation's read mark. Left out by a node that keeps no read marks, so a missing `unread` never means 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unread: Option<u32>,
    /// In the answer of a search only: the newest entry of the conversation that holds the text searched for. Left out
    /// when the agent matched by its name or its team alone, and always in the list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hit: Option<SearchHit>,
    /// The key custodies a device must have for the team's node to take its messages (the team's `talk.custody`), so
    /// that a client says before anyone writes whether this device can. Left out while the team takes none: its
    /// setting is wrong, and messages to its agents are off.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takes_custody: Vec<crate::org::Custody>,
}

/// The body of `POST /api/orgs/<org>/teams/<team>/conversations/<talkWith>/read`: the newest entry of the conversation
/// that has been on the screen. The node takes it as it is given, and moves the read mark only forward.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[ts(export)]
pub struct ReadThrough {
    /// The id of an entry of the conversation (a message's, a reply's, or a held reply's).
    pub through: String,
}

impl ReadThrough {
    /// The most characters an entry's id can have in a body.
    pub const MOST_ID_CHARACTERS: usize = 200;

    /// Why the body is not one, in the node's words, or `None`.
    pub fn problem(&self) -> Option<&'static str> {
        let chars = self.through.chars().count();
        if chars == 0
            || chars > Self::MOST_ID_CHARACTERS
            || self.through.chars().any(char::is_control)
        {
            return Some("through must be the id of an entry of the conversation");
        }
        None
    }
}

/// The body of `POST /api/conversations/search`: the words to look for. They are in the body and never in a URL, which a
/// proxy or an access service logs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[ts(export)]
pub struct SearchQuery {
    pub q: String,
}

impl SearchQuery {
    /// The most characters a query can have.
    pub const MOST_CHARACTERS: usize = 100;

    /// Why the body is not a query, in the node's words (which never hold the query), or `None`.
    pub fn problem(&self) -> Option<&'static str> {
        if self.q.trim().is_empty() {
            return Some("q must have something in it");
        }
        if self.q.chars().count() > Self::MOST_CHARACTERS {
            return Some("q is too long");
        }
        None
    }
}

/// The newest entry of a conversation that holds the words searched for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SearchHit {
    /// The entry's id, as `ReadThrough` names it.
    pub id: String,
    pub at: Timestamp,
    pub kind: LastEntryKind,
    /// The entry's words as one short line around the match, cut as `LastEntry::text` is.
    pub text: String,
}

/// The answer to a read mark: the conversation's `unread` after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReadMarked {
    pub unread: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct LastEntry {
    pub at: Timestamp,
    pub kind: LastEntryKind,
    /// The entry's words as one short line, cut by the node (at most 160 characters, `…` last when it was cut). Left out
    /// for a reply held back (`held`), whose words were never kept, and for an entry with nothing on any line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Where the account's message is, as the conversation's own entry says it: only for `message`, so that a row can
    /// say that it did not arrive (`expired`, `refused`). Left out for a reply, and by a node from before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<MessageState>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LastEntryKind {
    /// The account's message.
    Message,
    /// The agent's reply.
    Reply,
    /// A reply that was held back: its words were never kept, so the entry has no `text`.
    Held,
}

/// One conversation of the account with one agent, oldest entry first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct Conversation {
    pub org: Id,
    pub team: Id,
    pub team_label: String,
    pub talk_with: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<PersonState>,
    /// When the home node last read the conversation from the team's node (or its runtime). Left out until it has:
    /// a client then shows that it is being read, never "no messages".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_at: Option<Timestamp>,
    pub is_awaiting_reply: bool,
    /// The node stopped asking the agent for a reply to the account's latest message: held replies named it up to the
    /// most the node takes (`limits::HELD_ANSWERS`), and no reply that was not held named it. Then
    /// `isAwaitingReply` is false, and the message will not be answered. Left out when false. A client says it from this
    /// field and never counts held replies itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, type = "boolean")]
    pub has_stopped_asking: bool,
    /// How many of `entries` are replies the account has not read, held ones included: the list's `unread`. Left out by
    /// a node that keeps no read marks (or cannot read them now), so a missing one never means 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unread: Option<u32>,
    /// The id of the first of those replies, in the order of `entries`: where a client draws the line of the new
    /// replies. Left out when there is none, and with `unread`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_unread: Option<String>,
    pub entries: Vec<ConversationItem>,
}

/// An entry of a conversation: the account's message with where it is, the agent's reply, or a reply held back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum ConversationItem {
    #[serde(rename_all = "camelCase")]
    Message {
        id: EnvelopeId,
        at: Timestamp,
        text: String,
        state: MessageState,
        /// Why it was refused, as the node words it: never the runtime's own text.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        reason: Option<String>,
        /// Why sending it again would change nothing, as things are now: `agentGone` (`RefusalCode`) on a refused message
        /// whose agent has left the org. A text, as `Refusal::code` is. Left out for every other message.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        code: Option<String>,
        /// Which part of the way has not answered, and since when: only of a `queued` message. Left out while the node
        /// cannot say, and by an older node.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        waits_on: Option<crate::waits_on::WaitsOn>,
    },
    #[serde(rename_all = "camelCase")]
    Reply {
        id: String,
        at: Timestamp,
        text: String,
        in_reply_to: Vec<EnvelopeId>,
        /// Written again after a held answer to one of its messages (agency#1544, RED-118): the agent knew its first
        /// answer was held, so the owner reads this one with that in mind. Left out when false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(optional, type = "boolean")]
        is_written_again: bool,
    },
    /// A reply that looked as if it held a secret: its text was never kept, and a client says so in its own words.
    #[serde(rename_all = "camelCase")]
    Held {
        id: String,
        at: Timestamp,
        in_reply_to: Vec<EnvelopeId>,
    },
}

/// Where a message the node took is (see "Kept message" in the glossary).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MessageState {
    /// The node holds it, and the agent's session does not have it yet.
    Queued,
    /// The agent's session has it (handed to its hook or its wake; never "read").
    Delivered,
    /// It did not reach the session within an hour of being written, and never will.
    Expired,
    /// The team's node, or the runtime, refused it; `reason` says why.
    Refused,
}

/// What a client is answered when it sends a message: kept and on its way (202), or already taken where it was going
/// (200). A refusal is an error with the node's reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MessageOutcome {
    Queued,
    Delivered,
}

/// The answer of `POST /api/orgs/<org>/teams/<team>/messages`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MessageResult {
    pub outcome: MessageOutcome,
}

/// The body of `POST /api/orgs/<org>/teams/<team>/messages`: the message as one of the account's devices signed it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct SignedMessageInput {
    pub message: crate::signed::Signed<crate::Message>,
}
