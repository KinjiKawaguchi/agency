//! When a message to an agent counts as answered (agency#1544): once a reply names it. A held reply (one that looked as
//! if it held a secret) is no answer, since the member never saw it: the agent writes it again without the secret.
//! After `HELD_ANSWERS` held replies the message takes no more answers, and counts as answered then, so that an agent
//! that keeps writing secrets cannot answer it in a loop.
use super::{ConversationRecord, MessageState, RecordEntry};
use agency_proto::agent_tools::limits::HELD_ANSWERS;
use agency_proto::EnvelopeId;

/// Whether `id` is answered, in the records of its team: a reply names it, or `HELD_ANSWERS` held replies do.
pub fn is_answered<'a>(
    records: impl IntoIterator<Item = &'a ConversationRecord> + Clone,
    id: &EnvelopeId,
) -> bool {
    has_reply(records.clone(), id) || held_answers(records, id) >= HELD_ANSWERS
}

/// Whether a reply that was not held names `id`.
pub fn has_reply<'a>(
    records: impl IntoIterator<Item = &'a ConversationRecord>,
    id: &EnvelopeId,
) -> bool {
    records.into_iter().any(|record| {
        matches!(&record.entry, RecordEntry::Reply { in_reply_to, .. } if in_reply_to.contains(id))
    })
}

/// How many held replies name `id`.
pub fn held_answers<'a>(
    records: impl IntoIterator<Item = &'a ConversationRecord>,
    id: &EnvelopeId,
) -> usize {
    records
        .into_iter()
        .filter(|record| {
            matches!(&record.entry, RecordEntry::Held { in_reply_to, .. } if in_reply_to.contains(id))
        })
        .count()
}

/// Whether an entry ends the wait for the messages before it: a reply, or a held reply whose every message takes no
/// more answers.
pub fn ends_the_wait<'a>(
    records: impl IntoIterator<Item = &'a ConversationRecord> + Clone,
    entry: &RecordEntry,
) -> bool {
    match entry {
        RecordEntry::Reply { .. } => true,
        RecordEntry::Held { in_reply_to, .. } => in_reply_to
            .iter()
            .all(|id| is_answered(records.clone(), id)),
        RecordEntry::Message { .. } => false,
    }
}

/// A message that waits for its answer or was delivered, the kind `isAwaitingReply` looks for.
pub(super) fn is_waiting(record: &ConversationRecord) -> bool {
    matches!(
        record.entry,
        RecordEntry::Message {
            state: MessageState::Queued | MessageState::Delivered,
            ..
        }
    )
}

/// Whether the node stopped asking the agent for a reply to the latest message that waits or was delivered: a held
/// reply named it up to `HELD_ANSWERS` and so ended its wait (`ends_the_wait`), and no reply that was not held named
/// it (a reply to an older message does not count). Where this holds, the conversation is not awaiting a reply either.
pub fn has_stopped_asking(records: &[&ConversationRecord]) -> bool {
    let Some(at) = records.iter().rposition(|record| is_waiting(record)) else {
        return false;
    };
    let RecordEntry::Message { id, .. } = &records[at].entry else {
        return false;
    };
    let after = &records[at + 1..];
    let ends_it = |record: &&&ConversationRecord| {
        matches!(&record.entry, RecordEntry::Held { in_reply_to, .. } if in_reply_to.contains(id))
            && ends_the_wait(records.iter().copied(), &record.entry)
    };
    after.iter().any(|record| ends_it(&record)) && !has_reply(records.iter().copied(), id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversations::MessageState;
    use agency_proto::Id;

    fn record(entry: RecordEntry) -> ConversationRecord {
        ConversationRecord {
            member: Id::parse("alice").unwrap(),
            participant: "lead".into(),
            at: "2026-12-02T10:00:00Z".into(),
            taken_at: "2026-12-02T10:00:00Z".into(),
            entry,
            seq: 0,
            handed: None,
        }
    }

    fn held(id: &EnvelopeId, n: usize) -> RecordEntry {
        RecordEntry::Held {
            id: format!("h-{n}"),
            in_reply_to: vec![id.clone()],
        }
    }

    #[test]
    fn a_held_reply_is_no_answer_until_the_message_took_the_most_held_replies() {
        let id = EnvelopeId::from_bytes([1; 16]);
        let mut records = vec![record(RecordEntry::Message {
            id: id.clone(),
            text: "What is the key?".into(),
            state: MessageState::Delivered,
            reason: None,
            is_unconfirmed: false,
        })];
        assert!(!is_answered(&records, &id));
        for n in 1..HELD_ANSWERS {
            records.push(record(held(&id, n)));
            assert!(!is_answered(&records, &id), "{n} held");
            assert!(!ends_the_wait(&records, &held(&id, n)));
        }
        records.push(record(held(&id, HELD_ANSWERS)));
        assert!(is_answered(&records, &id));
        assert!(ends_the_wait(&records, &held(&id, HELD_ANSWERS)));
        assert_eq!(held_answers(&records, &id), HELD_ANSWERS);
    }

    #[test]
    fn a_reply_answers_the_messages_it_names_only() {
        let (one, other) = (
            EnvelopeId::from_bytes([1; 16]),
            EnvelopeId::from_bytes([2; 16]),
        );
        let reply = RecordEntry::Reply {
            id: "r-1".into(),
            text: "Done.".into(),
            in_reply_to: vec![one.clone()],
        };
        let records = [record(reply.clone())];
        assert!(is_answered(&records, &one) && has_reply(&records, &one));
        assert!(!is_answered(&records, &other));
        assert!(ends_the_wait(&records, &reply));
    }

    fn message(id: &EnvelopeId, state: MessageState) -> ConversationRecord {
        record(RecordEntry::Message {
            id: id.clone(),
            text: "What is the key?".into(),
            state,
            reason: None,
            is_unconfirmed: false,
        })
    }

    fn held_for(ids: &[&EnvelopeId], n: usize) -> ConversationRecord {
        record(RecordEntry::Held {
            id: format!("h-{n}"),
            in_reply_to: ids.iter().map(|id| (*id).clone()).collect(),
        })
    }

    fn stopped(records: &[ConversationRecord]) -> bool {
        has_stopped_asking(&records.iter().collect::<Vec<_>>())
    }

    #[test]
    fn the_node_stops_asking_at_the_most_held_replies_and_not_one_before() {
        let id = EnvelopeId::from_bytes([1; 16]);
        let mut records = vec![message(&id, MessageState::Delivered)];
        assert!(!stopped(&records), "no reply held yet");
        for n in 1..HELD_ANSWERS {
            records.push(held_for(&[&id], n));
            assert!(!stopped(&records), "{n} held");
        }
        records.push(held_for(&[&id], HELD_ANSWERS));
        assert!(stopped(&records), "{HELD_ANSWERS} held");
    }

    #[test]
    fn a_queued_message_counts_as_a_delivered_one() {
        let id = EnvelopeId::from_bytes([1; 16]);
        let mut records = vec![message(&id, MessageState::Queued)];
        records.extend((1..=HELD_ANSWERS).map(|n| held_for(&[&id], n)));
        assert!(stopped(&records));
    }

    #[test]
    fn held_replies_of_other_messages_are_not_pooled() {
        let (one, other) = (
            EnvelopeId::from_bytes([1; 16]),
            EnvelopeId::from_bytes([2; 16]),
        );
        let mut records = vec![
            message(&one, MessageState::Delivered),
            message(&other, MessageState::Delivered),
        ];
        records.extend((1..HELD_ANSWERS).map(|n| held_for(&[&one], n)));
        records.extend((1..HELD_ANSWERS).map(|n| held_for(&[&other], n + 10)));
        assert!(
            !stopped(&records),
            "two held replies of each of two messages"
        );
    }

    #[test]
    fn only_the_latest_message_decides() {
        let (old, new) = (
            EnvelopeId::from_bytes([1; 16]),
            EnvelopeId::from_bytes([2; 16]),
        );
        let mut records = vec![message(&old, MessageState::Delivered)];
        records.extend((1..=HELD_ANSWERS).map(|n| held_for(&[&old], n)));
        assert!(stopped(&records));
        records.push(message(&new, MessageState::Delivered));
        assert!(!stopped(&records), "a newer message is asked again");
    }

    #[test]
    fn a_reply_that_names_the_message_and_was_not_held_means_the_node_did_not_stop() {
        let id = EnvelopeId::from_bytes([1; 16]);
        let mut records = vec![message(&id, MessageState::Delivered)];
        records.extend((1..=HELD_ANSWERS).map(|n| held_for(&[&id], n)));
        records.push(record(RecordEntry::Reply {
            id: "r-1".into(),
            text: "Done.".into(),
            in_reply_to: vec![id.clone()],
        }));
        assert!(!stopped(&records));
    }

    #[test]
    fn a_reply_to_an_older_message_does_not_hide_the_stop() {
        let (old, new) = (
            EnvelopeId::from_bytes([1; 16]),
            EnvelopeId::from_bytes([2; 16]),
        );
        let mut records = vec![
            message(&old, MessageState::Delivered),
            message(&new, MessageState::Delivered),
            record(RecordEntry::Reply {
                id: "r-1".into(),
                text: "About the first.".into(),
                in_reply_to: vec![old.clone()],
            }),
        ];
        records.extend((1..=HELD_ANSWERS).map(|n| held_for(&[&new], n)));
        assert!(stopped(&records));
    }

    #[test]
    fn a_message_that_was_refused_or_expired_is_not_asked_for_and_so_not_stopped() {
        let id = EnvelopeId::from_bytes([1; 16]);
        for state in [MessageState::Refused, MessageState::Expired] {
            let mut records = vec![message(&id, state)];
            records.extend((1..=HELD_ANSWERS).map(|n| held_for(&[&id], n)));
            assert!(!stopped(&records), "{state:?}");
        }
        assert!(!stopped(&[]));
    }

    #[test]
    fn the_held_replies_must_name_the_latest_message_to_stop_it() {
        let (old, new) = (
            EnvelopeId::from_bytes([1; 16]),
            EnvelopeId::from_bytes([2; 16]),
        );
        let mut records = vec![message(&old, MessageState::Delivered)];
        records.extend((1..=HELD_ANSWERS).map(|n| held_for(&[&old], n)));
        records.push(message(&new, MessageState::Delivered));
        records.extend((1..=HELD_ANSWERS).map(|n| held_for(&[&old], n + 10)));
        assert!(!stopped(&records), "held replies of the older message only");
    }
}
