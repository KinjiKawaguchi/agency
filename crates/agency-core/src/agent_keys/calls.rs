//! What the node remembers of the calls agent keys made, in memory: each signature it took, for as long as a signed time
//! is good (so that a copy is refused), and each key's calls of the last minute (so that a key makes at most
//! `CALLS_A_MINUTE`). A restart forgets both; a call signed before the node started is refused instead, so that a copy
//! taken before the restart is no good after it.
use crate::read_auth::SKEW_SECONDS;
use agency_proto::clock::{Duration, OffsetDateTime};
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, MutexGuard};

/// Whether a call signed at `signed_at` is in time at `now`: within `SKEW_SECONDS` either way, exactly. It is the one bound
/// for both the time check and how long a taken signature is kept, so that a copy is known for as long as its time is good.
pub fn is_in_time(signed_at: OffsetDateTime, now: OffsetDateTime) -> bool {
    (now - signed_at).abs() <= Duration::seconds(SKEW_SECONDS)
}

/// The most calls one key makes in a minute.
pub const CALLS_A_MINUTE: usize = 60;

#[derive(Default)]
struct Seen {
    /// Each signature taken, with its signed time.
    signatures: HashMap<String, OffsetDateTime>,
    /// Each key's calls of the last minute, by fingerprint, oldest first.
    recent: HashMap<String, VecDeque<OffsetDateTime>>,
}

pub struct AgentCalls {
    started_at: OffsetDateTime,
    seen: Mutex<Seen>,
}

impl AgentCalls {
    pub fn new(started_at: OffsetDateTime) -> Self {
        Self {
            started_at,
            seen: Mutex::default(),
        }
    }

    /// When this node started: a call signed before it is refused.
    pub fn started_at(&self) -> OffsetDateTime {
        self.started_at
    }

    fn seen(&self) -> MutexGuard<'_, Seen> {
        self.seen
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Takes `signature` once: false for one taken already while its time is good. Only a signature that checked out
    /// is offered, so only granted keys fill this, each at most `CALLS_A_MINUTE` times a minute.
    pub fn accept_once(
        &self,
        signature: &str,
        signed_at: OffsetDateTime,
        now: OffsetDateTime,
    ) -> bool {
        let mut seen = self.seen();
        seen.signatures.retain(|_, at| is_in_time(*at, now));
        if seen.signatures.contains_key(signature) {
            return false;
        }
        seen.signatures.insert(signature.to_owned(), signed_at);
        true
    }

    /// Counts a call of the key `fingerprint`: false, and not counted, when it made `CALLS_A_MINUTE` in the last minute.
    pub fn is_within_rate(&self, fingerprint: &str, now: OffsetDateTime) -> bool {
        let minute = Duration::minutes(1);
        let mut seen = self.seen();
        seen.recent
            .retain(|_, calls| calls.back().is_some_and(|last| now - *last < minute));
        let calls = seen.recent.entry(fingerprint.to_owned()).or_default();
        while calls.front().is_some_and(|first| now - *first >= minute) {
            calls.pop_front();
        }
        if calls.len() >= CALLS_A_MINUTE {
            return false;
        }
        calls.push_back(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> OffsetDateTime {
        agency_proto::clock::parse("2026-12-03T12:00:00Z").unwrap()
    }

    #[test]
    fn a_signature_is_taken_once_while_its_time_is_good() {
        let calls = AgentCalls::new(now());
        assert!(calls.accept_once("s", now(), now()));
        assert!(!calls.accept_once("s", now(), now() + Duration::seconds(SKEW_SECONDS)));
        assert!(calls.accept_once("t", now(), now()), "another signature");
        assert!(
            !calls.accept_once("s", now(), now() - Duration::seconds(SKEW_SECONDS)),
            "the window is either way"
        );
        assert!(
            calls.accept_once("s", now(), now() + Duration::seconds(SKEW_SECONDS + 1)),
            "forgotten once its time is no good, when the skew refuses it anyway"
        );
    }

    #[test]
    fn a_time_is_good_up_to_the_bound_exactly_and_not_a_millisecond_past_it() {
        let bound = Duration::seconds(SKEW_SECONDS);
        let past = bound + Duration::milliseconds(1);
        assert!(is_in_time(now(), now() + bound));
        assert!(is_in_time(now(), now() - bound));
        assert!(!is_in_time(now(), now() + past), "late");
        assert!(!is_in_time(now(), now() - past), "ahead");
    }

    #[test]
    fn a_key_makes_at_most_sixty_calls_a_minute_and_others_are_not_held_by_it() {
        let calls = AgentCalls::new(now());
        for n in 0..CALLS_A_MINUTE {
            let at = now() + Duration::milliseconds(n as i64);
            assert!(calls.is_within_rate("a", at), "call {n}");
        }
        assert!(!calls.is_within_rate("a", now() + Duration::seconds(59)));
        assert!(calls.is_within_rate("b", now() + Duration::seconds(59)));
        assert!(
            calls.is_within_rate("a", now() + Duration::seconds(60)),
            "a minute after the first call"
        );
        assert!(!calls.is_within_rate("a", now() + Duration::seconds(60)));
    }
}
