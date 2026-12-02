//! The held answers an agent gave through `talkReply` that the node has not read back yet (agency#1544). The node counts
//! a message's held answers in its records (`conversations::held_answers`), which it reads from the runtime seconds
//! later; until then, these count them, with the answers under way, so that neither a quick loop nor answers sent at
//! once take a message past `HELD_ANSWERS`. In memory only: a restart loses only what the next read brings back.
use agency_proto::agent_tools::limits::HELD_ANSWERS;
use agency_proto::clock::{Duration, OffsetDateTime};
use agency_proto::{EnvelopeId, Id};
use std::collections::HashMap;
use std::sync::Mutex;

/// How long a held answer is counted here: far longer than the node takes to read it back.
const COUNTED_MINUTES: i64 = 60;

type Key = (Id, Id, EnvelopeId);

#[derive(Default)]
struct Given {
    held: usize,
    under_way: usize,
    last: Option<OffsetDateTime>,
}

#[derive(Default)]
pub struct HeldAnswers(Mutex<HashMap<Key, Given>>);

/// One answer under way to a message: `held` counts it once the runtime held it; dropped, it is no longer under way.
pub struct Slot<'a> {
    answers: &'a HeldAnswers,
    key: Key,
}

impl HeldAnswers {
    /// A place for one more answer to `message` of `org`/`team`, whose records name it in `kept` held replies; `None`
    /// once the held answers, those kept, those given here and those under way, are `HELD_ANSWERS`.
    pub fn reserve(
        &self,
        org: &Id,
        team: &Id,
        message: &EnvelopeId,
        kept: usize,
        now: OffsetDateTime,
    ) -> Option<Slot<'_>> {
        let mut given = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let oldest = now - Duration::minutes(COUNTED_MINUTES);
        given.retain(|_, one| one.under_way > 0 || one.last.is_some_and(|at| at > oldest));
        let key = (org.clone(), team.clone(), message.clone());
        let one = given.entry(key.clone()).or_default();
        if kept.max(one.held) + one.under_way >= HELD_ANSWERS {
            return None;
        }
        one.under_way += 1;
        Some(Slot { answers: self, key })
    }
}

impl Slot<'_> {
    /// The runtime held this answer.
    pub fn held(self, now: OffsetDateTime) {
        let mut given = self
            .answers
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(one) = given.get_mut(&self.key) {
            one.held += 1;
            one.last = Some(now);
        }
    }
}

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        let mut given = self
            .answers
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(one) = given.get_mut(&self.key) {
            one.under_way = one.under_way.saturating_sub(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> OffsetDateTime {
        agency_proto::clock::parse("2026-12-02T10:00:00Z").unwrap()
    }

    fn ids() -> (Id, Id, EnvelopeId) {
        (
            Id::parse("acme").unwrap(),
            Id::parse("app").unwrap(),
            EnvelopeId::from_bytes([1; 16]),
        )
    }

    #[test]
    fn held_answers_given_here_and_under_way_count_until_they_are_read_back() {
        let answers = HeldAnswers::default();
        let (org, team, message) = ids();
        for _ in 0..HELD_ANSWERS - 1 {
            answers
                .reserve(&org, &team, &message, 0, now())
                .unwrap()
                .held(now());
        }
        let last = answers.reserve(&org, &team, &message, 0, now()).unwrap();
        assert!(
            answers.reserve(&org, &team, &message, 0, now()).is_none(),
            "one under way counts"
        );
        drop(last);
        answers
            .reserve(&org, &team, &message, 0, now())
            .expect("an answer that was not held frees its place")
            .held(now());
        assert!(answers.reserve(&org, &team, &message, 0, now()).is_none());
        assert!(
            answers
                .reserve(&org, &team, &message, HELD_ANSWERS - 1, now())
                .is_none(),
            "the larger count of the two counts"
        );

        let later = now() + Duration::minutes(COUNTED_MINUTES + 1);
        assert!(
            answers
                .reserve(&org, &team, &message, HELD_ANSWERS, later)
                .is_none(),
            "what the records keep counts"
        );
        assert!(
            answers.reserve(&org, &team, &message, 0, later).is_some(),
            "an hour on, the node has read them back, and only its records count"
        );
    }
}
