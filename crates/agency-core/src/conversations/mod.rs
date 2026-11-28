//! A team's conversations with its agents (docs/protocol.md, "Messages to agents"): the team's node is their one
//! writer. It takes a member's message only after its own checks (`accept`), hands it to the team's runtime, and keeps
//! what became of it with the agent's replies, for each member, team and agent: the last `MOST_PER_CONVERSATION` entries
//! and at most `KEPT_DAYS` days. No log line, metric or error carries a message's or a reply's text.
mod accept;
mod keep;
pub mod refusal;

pub use accept::{accept_message, MESSAGES_PER_HOUR};
pub(crate) use keep::{apply_here, settled};
pub use keep::{keep_message, Kept, MOST_WAITING_PER_TEAM};

use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::{EnvelopeId, Id};
use serde::{Deserialize, Serialize};

/// The most entries kept of one conversation (one member, one team, one agent).
pub const MOST_PER_CONVERSATION: usize = 500;
/// How long an entry is kept.
pub const KEPT_DAYS: i64 = 30;

/// One entry of a conversation as the team's node keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationRecord {
    /// The member who wrote the message, or whom the reply answers.
    pub member: Id,
    /// The agent: its `talkWith`.
    pub participant: String,
    /// The time the entry carries: a message's own `at`, as its device wrote it.
    pub at: String,
    /// When this node took it, by its own clock: what the rate counts.
    pub taken_at: String,
    pub entry: RecordEntry,
}

impl ConversationRecord {
    /// Whether this is the message `id`.
    pub fn is_message(&self, id: &EnvelopeId) -> bool {
        matches!(&self.entry, RecordEntry::Message { id: kept, .. } if kept == id)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RecordEntry {
    /// The member's message, with where it is.
    #[serde(rename_all = "camelCase")]
    Message {
        id: EnvelopeId,
        text: String,
        state: MessageState,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    /// The agent's reply to the messages it answers.
    #[serde(rename_all = "camelCase")]
    Reply {
        id: String,
        text: String,
        in_reply_to: Vec<EnvelopeId>,
    },
    /// A reply held back because it looked as if it held a secret: its text was never kept.
    #[serde(rename_all = "camelCase")]
    Held {
        id: String,
        in_reply_to: Vec<EnvelopeId>,
    },
}

/// Where a message the node took is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MessageState {
    /// The node holds it, and the agent's session does not have it yet.
    Queued,
    /// The agent's session has it (never "read").
    Delivered,
    /// It did not reach the session within its hour, and never will.
    Expired,
    /// The runtime refused it; `reason` says why in the node's words.
    Refused,
}

/// The records kept of a team after `added`: none older than `KEPT_DAYS`, and at most `MOST_PER_CONVERSATION` of each
/// conversation, the newest kept. The order of the rest is kept.
pub fn pruned(records: Vec<ConversationRecord>, now: OffsetDateTime) -> Vec<ConversationRecord> {
    let oldest = now - Duration::days(KEPT_DAYS);
    let young: Vec<ConversationRecord> = records
        .into_iter()
        .filter(|record| clock::parse(&record.at).is_none_or(|at| at >= oldest))
        .collect();
    let mut kept_per: std::collections::HashMap<(Id, String), usize> =
        std::collections::HashMap::new();
    let mut kept: Vec<ConversationRecord> = young
        .into_iter()
        .rev()
        .filter(|record| {
            let count = kept_per
                .entry((record.member.clone(), record.participant.clone()))
                .or_default();
            *count += 1;
            *count <= MOST_PER_CONVERSATION
        })
        .collect();
    kept.reverse();
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(member: &str, participant: &str, at: &str, n: u8) -> ConversationRecord {
        ConversationRecord {
            member: Id::parse(member).unwrap(),
            participant: participant.into(),
            at: at.into(),
            taken_at: at.into(),
            entry: RecordEntry::Message {
                id: EnvelopeId::from_bytes([n; 16]),
                text: "hi".into(),
                state: MessageState::Queued,
                reason: None,
            },
        }
    }

    #[test]
    fn an_entry_older_than_thirty_days_is_dropped() {
        let now = clock::parse("2026-12-31T00:00:00Z").unwrap();
        let kept = pruned(
            vec![
                message("owner", "lead", "2026-11-30T23:59:59Z", 1),
                message("owner", "lead", "2026-12-01T00:00:00Z", 2),
            ],
            now,
        );
        assert_eq!(
            kept,
            vec![message("owner", "lead", "2026-12-01T00:00:00Z", 2)]
        );
    }

    #[test]
    fn each_conversation_keeps_its_newest_five_hundred() {
        let now = clock::parse("2026-11-29T12:00:00Z").unwrap();
        let mut records: Vec<_> = (0..501)
            .map(|n| message("owner", "lead", "2026-11-29T11:00:00Z", (n % 250) as u8))
            .collect();
        records.push(message("owner", "swe-1", "2026-11-29T11:00:00Z", 1));
        let kept = pruned(records.clone(), now);
        assert_eq!(kept.len(), 501, "500 of lead's, and swe-1's one");
        assert_eq!(kept[0], records[1], "the oldest of lead's was dropped");
        assert_eq!(kept.last(), records.last());
    }
}
