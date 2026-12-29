//! The read marks of the account's conversations (docs/protocol.md, "The list of conversations"): the newest entry of a
//! conversation that has been on a screen, kept by the home node, one for the account and not for each device. The node
//! counts the replies after it (`unread`); a client never counts them. A mark is the entry's id and its place in the
//! team's order of changes (`seq`), which is never reused, so replies after it are counted even when the entry has since
//! been pruned.
use super::client_reads::of_conversation;
use super::{ConversationRecord, RecordEntry};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use agency_proto::{clock, Id, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Where one conversation has been read to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadMark {
    /// The id of the entry the reader had read.
    pub id: String,
    /// The place in the team's order of changes up to which the replies are read: that of the newest reply at or before
    /// the entry.
    pub seq: u64,
}

/// What the node keeps of the account's reading (`conversation-reads.json`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationReads {
    /// When the node began keeping read marks, by its own clock. A conversation never marked counts the replies this node
    /// took after it, so the replies of the days before are not all new on the first day.
    pub since: String,
    /// The mark of each conversation, keyed `<org>/<team>/<talkWith>`.
    #[serde(default)]
    pub marks: BTreeMap<String, ReadMark>,
}

fn key(org: &Id, team: &Id, talk_with: &str) -> String {
    format!("{org}/{team}/{talk_with}")
}

/// Keeps the time the node began keeping read marks, once: a node that has none yet has them from now. A file of marks
/// that cannot be read is an error, so the node does not open over it and the marks can be repaired or moved aside.
pub fn begin_reads(node: &Node) -> Result<()> {
    if node.store().conversation_reads()?.is_some() {
        return Ok(());
    }
    node.store().save_conversation_reads(&ConversationReads {
        since: clock::format(node.now()),
        marks: BTreeMap::new(),
    })
}

/// The number of the agent's replies that the account has not read in one conversation (`new_replies`).
pub(super) fn unread_of(
    reads: &ConversationReads,
    org: &Id,
    team: &Id,
    talk_with: &str,
    theirs: &[&ConversationRecord],
) -> u32 {
    count(&new_replies(reads, org, team, talk_with, theirs))
}

/// The number of `replies`, as the wire counts them.
pub(super) fn count(replies: &[&ConversationRecord]) -> u32 {
    u32::try_from(replies.len()).unwrap_or(u32::MAX)
}

/// The agent's replies, held ones included, that the account has not read in one conversation, in its order. An entry
/// whose time cannot be read is in no answer, so it is not one of them.
pub(super) fn new_replies<'a>(
    reads: &ConversationReads,
    org: &Id,
    team: &Id,
    talk_with: &str,
    theirs: &[&'a ConversationRecord],
) -> Vec<&'a ConversationRecord> {
    let mark = reads.marks.get(&key(org, team, talk_with));
    let since = clock::parse(&reads.since);
    let is_new = |record: &&ConversationRecord| {
        let is_reply = matches!(
            record.entry,
            RecordEntry::Reply { .. } | RecordEntry::Held { .. }
        );
        if !is_reply || Timestamp::parse(&record.at).is_err() {
            return false;
        }
        match mark {
            Some(mark) => record.seq > mark.seq,
            None => clock::parse(&record.taken_at)
                .zip(since)
                .is_none_or(|(taken, since)| taken > since),
        }
    };
    theirs.iter().copied().filter(is_new).collect()
}

pub(super) fn id_of(entry: &RecordEntry) -> &str {
    match entry {
        RecordEntry::Message { id, .. } => id.as_str(),
        RecordEntry::Reply { id, .. } | RecordEntry::Held { id, .. } => id,
    }
}

/// The place in the team's order of changes that a mark through the entry at `position` stands for: the highest of the
/// replies (held ones included) at or before it in the conversation's order, and 0 when there is none. A message's own
/// number is not used: a change of its state gives it a new one, past the replies kept after it, and a mark there would
/// count those replies as read. A reply is never renumbered, so this point stays where it is.
fn reply_seq_through(theirs: &[&ConversationRecord], position: usize) -> u64 {
    theirs[..=position]
        .iter()
        .filter(|record| {
            matches!(
                record.entry,
                RecordEntry::Reply { .. } | RecordEntry::Held { .. }
            )
        })
        .map(|record| record.seq)
        .max()
        .unwrap_or(0)
}

/// Moves the read mark of a conversation to the entry `through`, when that is forward of the mark kept, and answers the
/// conversation's `unread`. An entry the conversation does not hold is not found.
pub fn mark_read(node: &Node, org: &Id, team: &Id, talk_with: &str, through: &str) -> Result<u32> {
    let unknown = || Error::not_found("no such entry in this conversation");
    let doc = crate::orgs::load(node, org).map_err(|_| unknown())?;
    let me = doc
        .body
        .member(&node.account())
        .map(|person| person.id.clone())
        .ok_or_else(unknown)?;
    let records = node.store().conversation(org, team)?;
    let theirs = of_conversation(&records, &me, talk_with);
    let position = theirs
        .iter()
        .position(|record| id_of(&record.entry) == through)
        .ok_or_else(unknown)?;
    let seq = reply_seq_through(&theirs, position);
    let _intake = node.intake();
    let mut reads = node
        .store()
        .conversation_reads()?
        .ok_or_else(|| Error::new(ErrorKind::Unavailable, "the node keeps no read marks yet"))?;
    let key = key(org, team, talk_with);
    let is_forward = reads.marks.get(&key).is_none_or(|mark| seq > mark.seq);
    if is_forward {
        reads.marks.insert(
            key,
            ReadMark {
                id: through.to_owned(),
                seq,
            },
        );
        node.store().save_conversation_reads(&reads)?;
    }
    Ok(unread_of(&reads, org, team, talk_with, &theirs))
}
