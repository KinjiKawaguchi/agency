//! A team's conversations with its agents (docs/protocol.md, "Messages to agents"): the team's node is their one
//! writer. It takes a member's message only after its own checks (`accept`), hands it to the team's runtime, and keeps
//! what became of it with the agent's replies, for each member, team and agent: the last `MOST_PER_CONVERSATION` entries
//! and at most `KEPT_DAYS` days. No log line, metric or error carries a message's or a reply's text.
pub(crate) mod accept;
mod answered;
mod client_reads;
mod feed;
mod gone;
mod hit_line;
mod keep;
mod last_line;
mod reads;
pub mod refusal;
mod replies;
mod runtime_read;
mod search;
mod team_node_read;

pub(crate) use accept::check_agent;
pub use accept::{accept_message, MESSAGES_PER_HOUR};
pub use answered::{ends_the_wait, has_reply, has_stopped_asking, held_answers, is_answered};
pub(crate) use keep::{apply_here, refused_here, settled};
pub use keep::{keep_message, Kept, MOST_WAITING_PER_TEAM};

pub use client_reads::{conversation, conversation_list, LIST_WAIT};
pub use feed::{feed_of, member_feed, FeedAsked};
pub use gone::MOST_VERSIONS_READ;
pub use reads::{begin_reads, mark_read, ConversationReads, ReadMark};
pub use replies::{agent_label, replies_for, tell_of_replies, ReplyRead};
pub use runtime_read::{
    cadence, due_wait, merge_runtime, read_runtime, Cadence, Merged, RuntimeRead,
    FAILED_WAITS_SECONDS, FLOOR_SECONDS,
};
pub use search::conversation_search;
pub use team_node_read::{is_team_node_due, read_team_node, TEAM_NODE_RECENT_EVERY_SECONDS};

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
    /// Where the entry stands in the team's order of changes: given when it is kept or changed (0 until then), and what
    /// a reader's cursor counts. Never reused, so a reader that asks after a number misses nothing kept since.
    #[serde(default)]
    pub seq: u64,
    /// On the home node, for a message: which node took it for the team, and when. Left out while it is on its way, for
    /// every other entry, and for a message kept by a release that did not write it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handed: Option<Handed>,
}

/// That a team's node took a message.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Handed {
    /// That node's origin: the org may have placed the team elsewhere since.
    pub node: String,
    /// When, by this node's clock.
    pub at: String,
}

impl ConversationRecord {
    /// The same record with another entry: a change, so it is given its place in the order anew when it is stored.
    pub fn changed(self, entry: RecordEntry) -> Self {
        Self {
            entry,
            seq: 0,
            ..self
        }
    }

    /// Whether this is the message `id`.
    pub fn is_message(&self, id: &EnvelopeId) -> bool {
        matches!(&self.entry, RecordEntry::Message { id: kept, .. } if kept == id)
    }
}

/// Whether the records say how the message `id` ended: its state is no longer `queued`, or its agent replied to it.
pub(crate) fn is_known(records: &[ConversationRecord], id: &EnvelopeId) -> bool {
    let is_queued = |record: &ConversationRecord| matches!(&record.entry, RecordEntry::Message { state, .. } if *state == MessageState::Queued);
    records
        .iter()
        .any(|record| record.is_message(id) && !is_queued(record))
        || is_answered(records, id)
}

/// The records with the message `id` set to `state`, with `reason` for a refusal, as the team's side says: a change,
/// numbered anew when stored. The text is never touched.
pub fn with_state(
    records: Vec<ConversationRecord>,
    id: &EnvelopeId,
    state: MessageState,
    reason: Option<String>,
) -> Vec<ConversationRecord> {
    with_word(records, id, state, reason, false)
}

/// As `with_state`, when this node ends the message by itself.
pub(crate) fn ended_here(
    records: Vec<ConversationRecord>,
    id: &EnvelopeId,
    state: MessageState,
    reason: Option<String>,
) -> Vec<ConversationRecord> {
    with_word(records, id, state, reason, true)
}

fn with_word(
    records: Vec<ConversationRecord>,
    id: &EnvelopeId,
    state: MessageState,
    reason: Option<String>,
    is_unconfirmed: bool,
) -> Vec<ConversationRecord> {
    records
        .into_iter()
        .map(|record| match record.entry.clone() {
            RecordEntry::Message { id: kept, text, .. } if &kept == id => {
                record.changed(RecordEntry::Message {
                    id: kept,
                    text,
                    state,
                    reason: reason.clone(),
                    is_unconfirmed,
                })
            }
            _ => record,
        })
        .collect()
}

/// What a node keeps of a team's conversations beside its entries: the next number of the order, and the cursor the
/// team's runtime gave last.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationMarks {
    #[serde(default)]
    pub next_seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime_cursor: Option<String>,
    /// For a team on another node: the cursor its node gave last in the member's own feed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_node_cursor: Option<String>,
    /// When this node last read the team's conversations (from its runtime, or from its node): a client says "being
    /// read" until there is one, never "no messages".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_at: Option<String>,
}

/// Stores a team's records: each new or changed one (`seq` 0) is given the next number of the order, then what is past
/// the limits is dropped. Every write of a team's conversations goes through here, and the caller holds the lock that
/// guards that team's file from the read before to this write, so that no update is lost and no number is given twice:
/// on the team's node, the write lock (`accept_message`, `read_runtime`, and `refused_here` for what the team refused); on the member's home node, for a team on
/// another node, the intake (`keep_message`, and the outbox's `settled`). A node either runs a team or not, so one file
/// is written under one of them only.
pub fn store(
    node: &crate::node::Node,
    org: &Id,
    team: &Id,
    records: Vec<ConversationRecord>,
) -> crate::error::Result<()> {
    let marks = node.store().conversation_marks(org, team)?;
    let (records, next_seq) = numbered(records, marks.next_seq);
    let records = pruned(records, node.now());
    node.store().save_conversation(org, team, &records)?;
    node.store()
        .save_conversation_marks(org, team, &ConversationMarks { next_seq, ..marks })
}

/// The records with every unnumbered one given the next number, in order, and the number after the last given.
fn numbered(records: Vec<ConversationRecord>, next: u64) -> (Vec<ConversationRecord>, u64) {
    let highest = records.iter().map(|record| record.seq).max().unwrap_or(0);
    let mut next = next.max(highest + 1);
    let records = records
        .into_iter()
        .map(|record| {
            if record.seq != 0 {
                return record;
            }
            let seq = next;
            next += 1;
            ConversationRecord { seq, ..record }
        })
        .collect();
    (records, next)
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
        /// The state is this node's own word: it ended the message by its clock or its tries, and what the team's side
        /// says of it later holds instead.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        is_unconfirmed: bool,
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
                is_unconfirmed: false,
            },
            seq: 0,
            handed: None,
        }
    }

    #[test]
    fn a_new_or_changed_record_is_numbered_after_every_number_given_before() {
        let one = ConversationRecord {
            seq: 4,
            ..message("owner", "lead", "2026-11-29T11:00:00Z", 1)
        };
        let two = message("owner", "lead", "2026-11-29T11:00:00Z", 2);
        let (records, next) = numbered(vec![one.clone(), two], 9);
        assert_eq!((records[0].seq, records[1].seq, next), (4, 9, 10));
        let (records, next) = numbered(
            vec![one, message("owner", "lead", "2026-11-29T11:00:00Z", 3)],
            1,
        );
        assert_eq!((records[1].seq, next), (5, 6), "never below a number kept");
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
