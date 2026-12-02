//! When a message to an agent counts as answered (agency#1544): once a reply names it. A held reply (one that looked as
//! if it held a secret) is no answer, since the member never saw it: the agent writes it again without the secret.
//! After `HELD_ANSWERS` held replies the message takes no more answers, and counts as answered then, so that an agent
//! that keeps writing secrets cannot answer it in a loop.
use super::{ConversationRecord, RecordEntry};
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
}
