//! The team's node reads its runtime's `conversation`: what became of the messages it handed over, and the agents'
//! replies (docs/protocol.md, "Messages to agents"). It keeps an entry only when it is about a message this node handed
//! to that agent from that member, and a reply only when every message it answers is such a message from the last
//! `REPLY_DAYS` days, at most `REPLIES_PER_HOUR` an hour from one agent to one member (RED-70). So a runtime cannot put
//! words in a conversation the member did not start. The rest is dropped and counted, never shown.
use super::{store, with_state, ConversationRecord, MessageState, RecordEntry};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::conversation::{
    ConversationEntry, ConversationEntryKind, MAX_FEED_LIMIT, MAX_WAIT_SECONDS,
};
use agency_proto::EnvelopeId;
use agency_proto::Id;

/// A message handed over less than this long ago with no reply yet is waited for.
pub const WAITING_MINUTES: i64 = 30;
/// A team with an entry this recent is read now and then; one with none is never read.
pub const RECENT_DAYS: i64 = 7;
/// A reply is kept only for messages handed over in this many days.
pub const REPLY_DAYS: i64 = 7;
/// The most replies kept from one agent to one member in an hour.
pub const REPLIES_PER_HOUR: usize = 60;
/// The least time between two reads of one team's runtime: a runtime may answer `waitSeconds` at once.
pub const FLOOR_SECONDS: u64 = 2;
/// How often a team with recent entries and nothing waited for is read.
pub const RECENT_EVERY_SECONDS: u64 = 60;
/// The waits after the 1st, 2nd, ... read that failed; the last one repeats.
pub const FAILED_WAITS_SECONDS: [u64; 4] = [2, 5, 15, 30];
/// The most pages read at once when the runtime says its answer was cut.
const MOST_PAGES: usize = 10;

/// How a team's conversations are read now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cadence {
    /// A reply is waited for: read again as soon as an answer comes, the runtime holding it up to 15 seconds.
    Waiting,
    /// Entries in the last `RECENT_DAYS` days, nothing waited for: every `RECENT_EVERY_SECONDS`.
    Recent,
    /// Nothing to read.
    Quiet,
}

/// How the team whose records these are is read at `now`.
pub fn cadence(records: &[ConversationRecord], now: OffsetDateTime) -> Cadence {
    let taken_since = |record: &ConversationRecord, since: OffsetDateTime| {
        clock::parse(&record.taken_at).is_some_and(|at| at > since)
    };
    let waits = records.iter().any(|record| match &record.entry {
        RecordEntry::Message { id, state, .. } => {
            matches!(state, MessageState::Queued | MessageState::Delivered)
                && taken_since(record, now - Duration::minutes(WAITING_MINUTES))
                && !super::is_answered(records, id)
        }
        _ => false,
    });
    if waits {
        return Cadence::Waiting;
    }
    let since = now - Duration::days(RECENT_DAYS);
    if records.iter().any(|record| taken_since(record, since)) {
        Cadence::Recent
    } else {
        Cadence::Quiet
    }
}

/// Whether a team is read now, and how long the runtime may hold its answer: given how it is read, the seconds since
/// its last read ended (none before the first), and how many reads in a row failed.
pub fn due_wait(cadence: Cadence, since_last: Option<u64>, failures: u32) -> Option<u32> {
    let pause = match failures {
        0 => FLOOR_SECONDS,
        n => FAILED_WAITS_SECONDS[(n as usize - 1).min(FAILED_WAITS_SECONDS.len() - 1)],
    };
    if since_last.is_some_and(|seconds| seconds < pause) {
        return None;
    }
    match cadence {
        Cadence::Waiting => Some(MAX_WAIT_SECONDS),
        Cadence::Recent if since_last.is_none_or(|seconds| seconds >= RECENT_EVERY_SECONDS) => {
            Some(0)
        }
        Cadence::Recent | Cadence::Quiet => None,
    }
}

/// The records after a runtime's entries were taken in, with how many entries were kept and how many dropped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merged {
    pub records: Vec<ConversationRecord>,
    pub kept: usize,
    pub dropped: usize,
    /// Of those kept, the replies and held replies new to the records: what the push pass tells the member of.
    pub replies: usize,
}

/// What one read of a team's runtime, or of a team's node, kept and dropped, and how many replies were new.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RuntimeRead {
    pub kept: usize,
    pub dropped: usize,
    pub replies: usize,
}

impl RuntimeRead {
    /// This read, and one more page of it.
    pub fn and(self, merged: &Merged) -> Self {
        Self {
            kept: self.kept + merged.kept,
            dropped: self.dropped + merged.dropped,
            replies: self.replies + merged.replies,
        }
    }
}

/// What one entry does to the records.
enum Taken {
    /// The message moves to the state, with the node's own words for a refusal.
    State(agency_proto::EnvelopeId, MessageState, Option<String>),
    Added(ConversationRecord),
    /// Already as it says.
    Same,
    Dropped,
}

/// Takes a runtime's checked entries into a team's records, in order.
pub fn merge_runtime(
    records: Vec<ConversationRecord>,
    entries: &[ConversationEntry],
    now: OffsetDateTime,
) -> Merged {
    entries.iter().fold(
        Merged {
            records,
            kept: 0,
            dropped: 0,
            replies: 0,
        },
        |merged, entry| match taken(&merged.records, entry, now) {
            Taken::State(id, state, reason) => Merged {
                records: with_state(merged.records, &id, state, reason),
                kept: merged.kept + 1,
                ..merged
            },
            Taken::Added(record) => Merged {
                records: [arrived(merged.records, &entry.in_reply_to), vec![record]].concat(),
                kept: merged.kept + 1,
                replies: merged.replies + 1,
                ..merged
            },
            Taken::Same => merged,
            Taken::Dropped => Merged {
                dropped: merged.dropped + 1,
                ..merged
            },
        },
    )
}

/// The records once an agent replied to the messages `ids`: one that this node had ended by itself did arrive.
fn arrived(records: Vec<ConversationRecord>, ids: &[EnvelopeId]) -> Vec<ConversationRecord> {
    ids.iter().fold(records, |kept, id| {
        let is_ended_here = kept
            .iter()
            .any(|record| record.is_message(id) && is_unconfirmed(record));
        match is_ended_here {
            true => with_state(kept, id, MessageState::Delivered, None),
            false => kept,
        }
    })
}

/// Whether the record is a message whose end is this node's own word.
fn is_unconfirmed(record: &ConversationRecord) -> bool {
    matches!(
        record.entry,
        RecordEntry::Message {
            is_unconfirmed: true,
            ..
        }
    )
}

fn taken(records: &[ConversationRecord], entry: &ConversationEntry, now: OffsetDateTime) -> Taken {
    match entry.kind {
        ConversationEntryKind::Delivered => state_taken(records, entry, MessageState::Delivered),
        ConversationEntryKind::Expired => state_taken(records, entry, MessageState::Expired),
        ConversationEntryKind::Refused => state_taken(records, entry, MessageState::Refused),
        ConversationEntryKind::Reply | ConversationEntryKind::Held => {
            reply_taken(records, entry, now)
        }
        ConversationEntryKind::Unknown => Taken::Dropped,
    }
}

/// The message the entry names, as this node handed it to that agent from that member.
fn handed<'a>(
    records: &'a [ConversationRecord],
    entry: &ConversationEntry,
    id: &agency_proto::EnvelopeId,
) -> Option<(&'a ConversationRecord, MessageState)> {
    records.iter().find_map(|record| match &record.entry {
        RecordEntry::Message {
            id: kept, state, ..
        } if kept == id
            && record.member == entry.member
            && record.participant == entry.participant =>
        {
            Some((record, *state))
        }
        _ => None,
    })
}

/// `delivered`, `expired` and `refused` move a message that waits, or that this node ended by itself, and no other: a
/// delivered message is never refused after, nor one delivered that the team's side refused. The first word of that side
/// stays. Saying it again changes nothing; anything else is dropped. A refusal is
/// kept in the node's own words (`refused_why`), never the feed's.
fn state_taken(
    records: &[ConversationRecord],
    entry: &ConversationEntry,
    state: MessageState,
) -> Taken {
    let Some(id) = &entry.message else {
        return Taken::Dropped;
    };
    match handed(records, entry, id) {
        Some((record, now)) if now == state && !is_unconfirmed(record) => Taken::Same,
        Some((record, now)) if now == MessageState::Queued || is_unconfirmed(record) => {
            let reason = (state == MessageState::Refused)
                .then(|| refused_why(record, entry.refused_because.as_deref()));
            Taken::State(id.clone(), state, reason)
        }
        _ => Taken::Dropped,
    }
}

/// Why the team's side refused the message, in the node's own words: the reason `word` of the feed when it is one of the
/// protocol's. Without one, a message that this node had ended as refused keeps the reason it has, which says more.
fn refused_why(record: &ConversationRecord, word: Option<&str>) -> String {
    let told = super::refusal::runtime_refused(word);
    match &record.entry {
        RecordEntry::Message {
            state: MessageState::Refused,
            reason: Some(own),
            ..
        } if told == super::refusal::RUNTIME_REFUSED => own.clone(),
        _ => told,
    }
}

/// A reply or a held reply is kept once, when every message it answers was handed to that agent from that member in the
/// last `REPLY_DAYS` days, and the agent's replies to that member in the last hour are fewer than `REPLIES_PER_HOUR`.
fn reply_taken(
    records: &[ConversationRecord],
    entry: &ConversationEntry,
    now: OffsetDateTime,
) -> Taken {
    let is_this_reply = |record: &ConversationRecord| match &record.entry {
        RecordEntry::Reply { id, .. } | RecordEntry::Held { id, .. } => id == &entry.id,
        RecordEntry::Message { .. } => false,
    };
    if let Some(kept) = records.iter().find(|record| is_this_reply(record)) {
        let is_same_place = kept.member == entry.member && kept.participant == entry.participant;
        return if is_same_place {
            Taken::Same
        } else {
            Taken::Dropped
        };
    }
    let since = now - Duration::days(REPLY_DAYS);
    let answers_handed = entry.in_reply_to.iter().all(|id| {
        handed(records, entry, id).is_some_and(|(record, state)| {
            let is_open = matches!(state, MessageState::Queued | MessageState::Delivered);
            (is_open || is_unconfirmed(record))
                && clock::parse(&record.taken_at).is_some_and(|at| at > since)
        })
    });
    if entry.in_reply_to.is_empty() || !answers_handed || is_over_rate(records, entry, now) {
        return Taken::Dropped;
    }
    let kept = match (&entry.kind, &entry.text) {
        (ConversationEntryKind::Reply, Some(text)) => RecordEntry::Reply {
            id: entry.id.clone(),
            text: text.clone(),
            in_reply_to: entry.in_reply_to.clone(),
        },
        (ConversationEntryKind::Held, None) => RecordEntry::Held {
            id: entry.id.clone(),
            in_reply_to: entry.in_reply_to.clone(),
        },
        _ => return Taken::Dropped,
    };
    Taken::Added(ConversationRecord {
        member: entry.member.clone(),
        participant: entry.participant.clone(),
        at: entry.at.as_str().to_owned(),
        taken_at: clock::format(now),
        entry: kept,
        seq: 0,
        handed: None,
    })
}

fn is_over_rate(
    records: &[ConversationRecord],
    entry: &ConversationEntry,
    now: OffsetDateTime,
) -> bool {
    let since = now - Duration::hours(1);
    let recent = records
        .iter()
        .filter(|record| record.member == entry.member && record.participant == entry.participant)
        .filter(|record| {
            matches!(
                record.entry,
                RecordEntry::Reply { .. } | RecordEntry::Held { .. }
            )
        })
        .filter(|record| clock::parse(&record.taken_at).is_some_and(|at| at > since))
        .count();
    recent >= REPLIES_PER_HOUR
}

/// Reads a team's runtime once, holding its answer up to `wait_seconds`, and the next pages at once when it says its
/// answer was cut. An answer that fails its check is dropped whole by the runtime adapter (503). No word of the
/// runtime's goes into the error.
pub async fn read_runtime(
    node: &Node,
    org: &Id,
    team: &Id,
    wait_seconds: u32,
) -> Result<RuntimeRead> {
    let hosted = node
        .hosted(org, team)
        .ok_or_else(|| Error::not_found("not found"))?;
    let mut read = RuntimeRead::default();
    let mut wait = wait_seconds;
    for _ in 0..MOST_PAGES {
        let after = node.store().conversation_marks(org, team)?.runtime_cursor;
        let feed = node
            .runtime()
            .conversation(&hosted, after, MAX_FEED_LIMIT, wait)
            .await
            .map_err(|error| {
                Error::new(
                    ErrorKind::Unavailable,
                    format!(
                        "the team's runtime did not answer its conversation ({})",
                        error.status
                    ),
                )
            })?;
        wait = 0;
        let _guard = node.write_lock().lock().await;
        let kept = crate::strict_records::conversation_to_keep(node, org, team)?;
        let merged = merge_runtime(kept, &feed.entries, node.now());
        read = read.and(&merged);
        store(node, org, team, merged.records)?;
        let marks = node.store().conversation_marks(org, team)?;
        let marks = super::ConversationMarks {
            runtime_cursor: Some(feed.cursor),
            read_at: Some(node.now_text()),
            ..marks
        };
        node.store().save_conversation_marks(org, team, &marks)?;
        if !feed.truncated {
            break;
        }
    }
    Ok(read)
}

#[cfg(test)]
mod tests;
