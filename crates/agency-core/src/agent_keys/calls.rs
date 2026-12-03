//! What the node remembers of the calls agent keys made, in memory: each signature it took, for as long as a signed time
//! is good (so that a copy is refused), and each key's calls of the last minute (so that a key makes at most
//! `CALLS_A_MINUTE`). A restart forgets both; a call signed before `AHEAD_SECONDS` after the node started is refused
//! instead, so that a copy taken before the restart is no good after it.
use crate::read_auth::SKEW_SECONDS;
use agency_proto::clock::{Duration, OffsetDateTime};
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, MutexGuard};

/// How far ahead of the node's clock a call may be signed. A call the node took before a restart was signed at most
/// this far ahead of the clock then, so a node refuses calls signed earlier than this after its start.
pub const AHEAD_SECONDS: i64 = 30;

/// The most calls one key makes in a minute.
pub const CALLS_A_MINUTE: usize = 60;

/// The most signatures kept: past it, the one signed first goes, as for signed reads.
const SIGNATURES_KEPT: usize = 10_000;

/// Whether a call signed at `signed_at` is in time at `now`: at most `SKEW_SECONDS` old and at most `AHEAD_SECONDS`
/// ahead, exactly. The age is the one bound for both the time check and how long a taken signature is kept, so that a
/// copy is known for as long as its time is good.
pub fn is_in_time(signed_at: OffsetDateTime, now: OffsetDateTime) -> bool {
    !is_stale(signed_at, now) && signed_at - now <= Duration::seconds(AHEAD_SECONDS)
}

fn is_stale(signed_at: OffsetDateTime, now: OffsetDateTime) -> bool {
    now - signed_at > Duration::seconds(SKEW_SECONDS)
}

/// What became of a call offered to `AgentCalls::take`.
#[derive(Debug, PartialEq, Eq)]
pub enum Taken {
    /// Taken, and counted against its key's rate.
    Once,
    /// A signature taken already while its time is good.
    Copy,
    /// Its key made `CALLS_A_MINUTE` calls in the last minute: neither taken nor counted, so it may be sent again.
    TooMany,
}

#[derive(Default)]
struct Seen {
    /// Each signature taken, with its signed time.
    signatures: HashMap<String, OffsetDateTime>,
    /// Each key's calls of the last minute, by fingerprint, oldest first.
    recent: HashMap<String, VecDeque<OffsetDateTime>>,
}

impl Seen {
    fn forget_old(&mut self, now: OffsetDateTime) {
        let minute = Duration::minutes(1);
        self.signatures.retain(|_, at| !is_stale(*at, now));
        self.recent.retain(|_, calls| {
            while calls.front().is_some_and(|first| now - *first >= minute) {
                calls.pop_front();
            }
            !calls.is_empty()
        });
    }

    fn keep(&mut self, signature: &str, signed_at: OffsetDateTime) {
        if self.signatures.len() >= SIGNATURES_KEPT {
            let first = self
                .signatures
                .iter()
                .min_by_key(|(_, at)| **at)
                .map(|(signature, _)| signature.clone());
            if let Some(first) = first {
                self.signatures.remove(&first);
            }
        }
        self.signatures.insert(signature.to_owned(), signed_at);
    }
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

    /// Whether a call signed at `signed_at` cannot be one this node took before it started: signed `AHEAD_SECONDS` or
    /// more after the start.
    pub fn is_since_start(&self, signed_at: OffsetDateTime) -> bool {
        signed_at >= self.started_at + Duration::seconds(AHEAD_SECONDS)
    }

    fn seen(&self) -> MutexGuard<'_, Seen> {
        self.seen
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Takes the call of the key `fingerprint` signed with `signature`, under one lock: first the rate, without
    /// counting, then the signature once, then the count. Only a signature that checked out is offered, so only granted
    /// keys fill this.
    pub fn take(
        &self,
        fingerprint: &str,
        signature: &str,
        signed_at: OffsetDateTime,
        now: OffsetDateTime,
    ) -> Taken {
        let mut seen = self.seen();
        seen.forget_old(now);
        let made = seen.recent.get(fingerprint).map_or(0, VecDeque::len);
        if made >= CALLS_A_MINUTE {
            return Taken::TooMany;
        }
        if seen.signatures.contains_key(signature) {
            return Taken::Copy;
        }
        seen.keep(signature, signed_at);
        seen.recent
            .entry(fingerprint.to_owned())
            .or_default()
            .push_back(now);
        Taken::Once
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> OffsetDateTime {
        agency_proto::clock::parse("2026-12-03T12:00:00Z").unwrap()
    }

    fn seconds(n: i64) -> Duration {
        Duration::seconds(n)
    }

    #[test]
    fn a_signature_is_taken_once_for_as_long_as_its_time_is_good() {
        let calls = AgentCalls::new(now());
        assert_eq!(calls.take("a", "s", now(), now()), Taken::Once);
        assert_eq!(
            calls.take("a", "s", now(), now() + seconds(SKEW_SECONDS)),
            Taken::Copy
        );
        assert_eq!(
            calls.take("a", "t", now(), now() + seconds(SKEW_SECONDS)),
            Taken::Once,
            "another signature"
        );
        let ahead = now() + seconds(AHEAD_SECONDS);
        assert_eq!(calls.take("a", "u", ahead, now()), Taken::Once);
        assert_eq!(
            calls.take("a", "u", ahead, ahead + seconds(SKEW_SECONDS)),
            Taken::Copy,
            "one signed ahead is kept until its own time is too old"
        );
        assert_eq!(
            calls.take(
                "a",
                "s",
                now(),
                now() + seconds(SKEW_SECONDS) + Duration::milliseconds(1)
            ),
            Taken::Once,
            "forgotten once its time is no good, when the time check refuses it anyway"
        );
    }

    #[test]
    fn a_time_is_good_from_the_age_bound_to_the_ahead_bound_exactly() {
        let a_little = Duration::milliseconds(1);
        assert!(is_in_time(now(), now() + seconds(SKEW_SECONDS)));
        assert!(
            !is_in_time(now(), now() + seconds(SKEW_SECONDS) + a_little),
            "too old"
        );
        assert!(is_in_time(now() + seconds(AHEAD_SECONDS), now()));
        assert!(
            !is_in_time(now() + seconds(AHEAD_SECONDS) + a_little, now()),
            "too far ahead"
        );
    }

    #[test]
    fn a_call_is_since_the_start_from_the_ahead_bound_after_it() {
        let calls = AgentCalls::new(now());
        assert!(calls.is_since_start(now() + seconds(AHEAD_SECONDS)));
        assert!(!calls.is_since_start(now() + seconds(AHEAD_SECONDS) - Duration::milliseconds(1)));
    }

    #[test]
    fn a_key_makes_at_most_sixty_calls_a_minute_and_others_are_not_held_by_it() {
        let calls = AgentCalls::new(now());
        for n in 0..CALLS_A_MINUTE {
            let at = now() + Duration::milliseconds(n as i64);
            assert_eq!(
                calls.take("a", &format!("s{n}"), at, at),
                Taken::Once,
                "call {n}"
            );
        }
        let late = now() + seconds(59);
        assert_eq!(calls.take("a", "x", late, late), Taken::TooMany);
        assert_eq!(calls.take("b", "y", late, late), Taken::Once, "another key");
        let minute = now() + seconds(60);
        assert_eq!(
            calls.take("a", "x", late, minute),
            Taken::Once,
            "a call refused for the rate was not taken, so it is no copy a minute after the first call"
        );
        assert_eq!(
            calls.take("a", "z", minute, minute),
            Taken::TooMany,
            "and it was counted"
        );
    }

    #[test]
    fn at_most_so_many_signatures_are_kept_and_the_one_signed_first_goes() {
        let mut seen = Seen::default();
        for n in 0..=SIGNATURES_KEPT {
            seen.keep(&format!("s{n}"), now() + Duration::milliseconds(n as i64));
        }
        assert_eq!(seen.signatures.len(), SIGNATURES_KEPT);
        assert!(!seen.signatures.contains_key("s0"));
        assert!(seen.signatures.contains_key("s1"));
    }
}
