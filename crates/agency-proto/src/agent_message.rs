//! An agent's message to an agent of another team of the same org (docs/protocol.md, "Agent messages";
//! agency#1373). No one signs it: an agent has no key. The addressee's team's node takes it only from the node the
//! org definition places the sender's team on, by reading it back from there, and hands it to its team's runtime
//! with the op `agentMessage`. It is a colleague's words, never the owner's, so it is no `Message`.
use crate::ids::Id;
use crate::message::{
    expires_after, is_conversation_text, is_expired_at, is_fresh_at, is_talk_with, MessageId,
    MAX_TEXT,
};
use crate::runtime::RESERVED_NAMES;
use crate::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The optional operation name of `RuntimeCall::AgentMessage` in `Describe::ops`.
pub const AGENT_MESSAGE_OP: &str = "agentMessage";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct MessageFromAgent {
    /// 16 random bytes as hex, made by the sender's team's node; in the same set of taken ids as messages and
    /// envelopes.
    pub id: MessageId,
    pub org: Id,
    /// The addressee's team.
    pub team: Id,
    /// The addressee's `talkWith` in `team`, as that team's runtime gives it.
    pub to: String,
    /// The sender's team, which is never `team`: inside one team the harness carries what its agents write.
    pub from_team: Id,
    /// The sender's `talkWith` in `from_team`, so that an answer can name it as `to`.
    pub from: String,
    pub text: String,
    /// The agent message this one answers: a hint for the agent, which grants nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_reply_to: Option<MessageId>,
    /// When the sender's team's node took it from the agent, by that node's clock.
    pub at: String,
}

impl MessageFromAgent {
    /// Checks the shape (not where it came from, or the time's freshness). Called at each node's boundary.
    pub fn validate(&self) -> Result<(), String> {
        if !is_talk_with(&self.to) {
            return Err("malformed agent".into());
        }
        if !is_talk_with(&self.from) {
            return Err("malformed sender".into());
        }
        // A runtime keeps these names for itself (the owner, the board, an unverified writer): an agent message from
        // or to one would read as theirs.
        for name in [&self.to, &self.from] {
            if RESERVED_NAMES.contains(&name.as_str()) {
                return Err(format!(
                    "{name} is a name a team's runtime keeps for itself, not an agent's"
                ));
            }
        }
        if self.from_team == self.team {
            return Err("an agent of the same team is written to through its harness".into());
        }
        if !is_conversation_text(&self.text, MAX_TEXT) {
            return Err(format!(
                "an agent message is 1 to {MAX_TEXT} characters, with no control character but a line feed or a \
                 tab, and none that hides or reorders text"
            ));
        }
        Timestamp::parse(&self.at)
            .map(|_| ())
            .map_err(|_| "malformed time".into())
    }

    /// Whether it is older than it can be taken: as a member's message, more than an hour old.
    pub fn is_expired(&self, now: time::OffsetDateTime) -> bool {
        is_expired_at(&self.at, now)
    }

    /// Whether it may be taken now: at most an hour old, and at most 5 minutes ahead (clock skew).
    pub fn is_fresh(&self, now: time::OffsetDateTime) -> bool {
        is_fresh_at(&self.at, now)
    }

    /// When the runtime must have put it into the agent's session, or dropped it: `at` and an hour.
    pub fn expires_at(&self) -> Option<time::OffsetDateTime> {
        expires_after(&self.at)
    }

    /// The SHA-256 of `text`'s UTF-8 bytes as they are, as lowercase hex: what the addressee's node keeps of the text in
    /// its record of the message, for the runtime to check a message against before it hands it to the agent.
    pub fn text_sha256(&self) -> String {
        crate::digest::sha256_hex(self.text.as_bytes())
    }
}

/// The input of `agentMessage`: the message as the addressee's team's node read it back from the sender's team's
/// node. The runtime has nothing to check it against (no one signed it): the node's check is the one there is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RuntimeMessageFromAgent {
    pub message: MessageFromAgent,
    /// When the runtime must have put it into the agent's session, or dropped it.
    pub expires_at: Timestamp,
}

#[cfg(test)]
mod tests;
