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

/// The most signatures kept. A full record refuses new calls until its first one is too old to keep, rather than drop
/// one whose copy could then be taken again.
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
    /// Its key made `CALLS_A_MINUTE` calls in the last minute: neither taken nor counted, so it may be sent again after
    /// the seconds given.
    TooMany(u64),
    /// The node keeps `SIGNATURES_KEPT` signatures already: neither taken nor counted, so it may be sent again after the
    /// seconds given, when the first one kept is too old to keep.
    Full(u64),
}

/// Whole seconds from `now` until `then`, rounded up, and at least 1: what a `Retry-After` says.
fn seconds_until(then: OffsetDateTime, now: OffsetDateTime) -> u64 {
    let milliseconds = (then - now).whole_milliseconds().max(1);
    u64::try_from((milliseconds + 999) / 1000).unwrap_or(1)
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

    /// When the record has room again: once the first signature kept is too old to keep. `None` while it has room.
    fn room_at(&self) -> Option<OffsetDateTime> {
        if self.signatures.len() < SIGNATURES_KEPT {
            return None;
        }
        let first = self.signatures.values().min()?;
        Some(*first + Duration::seconds(SKEW_SECONDS) + Duration::milliseconds(1))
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
    /// counting, then the signature once, then the room to keep it, then the count. Only a signature that checked out is offered, so only granted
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
        let full_minute = seen
            .recent
            .get(fingerprint)
            .filter(|calls| calls.len() >= CALLS_A_MINUTE)
            .and_then(|calls| calls.front().copied());
        if let Some(first) = full_minute {
            return Taken::TooMany(seconds_until(first + Duration::minutes(1), now));
        }
        if seen.signatures.contains_key(signature) {
            return Taken::Copy;
        }
        if let Some(room_at) = seen.room_at() {
            return Taken::Full(seconds_until(room_at, now));
        }
        seen.signatures.insert(signature.to_owned(), signed_at);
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
        assert_eq!(
            calls.take("a", "x", late, late),
            Taken::TooMany(1),
            "until a minute after the first call"
        );
        assert_eq!(calls.take("b", "y", late, late), Taken::Once, "another key");
        let minute = now() + seconds(60);
        assert_eq!(
            calls.take("a", "x", late, minute),
            Taken::Once,
            "a call refused for the rate was not taken, so it is no copy a minute after the first call"
        );
        assert_eq!(
            calls.take("a", "z", minute, minute),
            Taken::TooMany(1),
            "and it was counted"
        );
    }

    #[test]
    fn a_full_record_refuses_a_new_call_until_its_first_signature_is_too_old_and_drops_none() {
        let calls = AgentCalls::new(now());
        {
            let mut seen = calls.seen();
            for n in 0..SIGNATURES_KEPT {
                let at = now() + Duration::milliseconds(n as i64);
                seen.signatures.insert(format!("s{n}"), at);
            }
        }
        let later = now() + seconds(10);
        assert_eq!(
            calls.take("a", "new", later, later),
            Taken::Full(291),
            "until the first one kept, signed 10 s before, is more than 300 s old"
        );
        assert_eq!(
            calls.take("a", "s0", later, later),
            Taken::Copy,
            "the first one is still known"
        );
        {
            let seen = calls.seen();
            assert_eq!(seen.signatures.len(), SIGNATURES_KEPT, "none dropped");
            assert!(!seen.signatures.contains_key("new"));
            assert!(seen.recent.is_empty(), "a refused call is not counted");
        }
        let room = now() + seconds(SKEW_SECONDS) + Duration::milliseconds(1);
        assert_eq!(
            calls.take("a", "new", room, room),
            Taken::Once,
            "once the first one is too old"
        );
    }

    #[test]
    fn a_retry_after_is_whole_seconds_rounded_up_and_at_least_one() {
        assert_eq!(seconds_until(now() + Duration::milliseconds(1), now()), 1);
        assert_eq!(
            seconds_until(now() + Duration::milliseconds(1001), now()),
            2
        );
        assert_eq!(seconds_until(now() + seconds(60), now()), 60);
        assert_eq!(seconds_until(now() - seconds(5), now()), 1);
        assert_eq!(seconds_until(now(), now()), 1, "never 0");
    }
}

/// The replay record, for every input in its bounds: a signature taken once is never taken again while its signed time is
/// good (`is_in_time`), whatever the record forgot in between.
///
/// Bounds: signed times from 300 s before to 30 s after the first take, in 250 ms steps; every later time up to 700 s
/// after it, in 750 ms steps; one call of another key halfway, which makes the record forget what is old.
/// Assumed: the node's clock does not step back after a jump forward (a jump forward forgets signatures, and a step back
/// would make their copies in time again), and the record is not full (a full record refuses new calls and forgets
/// nothing early, which `a_full_record_refuses_a_new_call_until_its_first_signature_is_too_old_and_drops_none` checks).
#[cfg(test)]
mod replay_record {
    use super::*;

    fn at(base: OffsetDateTime, quarter_seconds: i64) -> OffsetDateTime {
        base + Duration::milliseconds(quarter_seconds * 250)
    }

    #[test]
    fn a_taken_signature_is_never_taken_again_while_its_time_is_good() {
        let base = agency_proto::clock::parse("2026-12-03T12:00:00Z").unwrap();
        let mut checked = 0u64;
        for signed in -1200i64..=120 {
            let signed_at = at(base, signed);
            assert!(is_in_time(signed_at, base));
            for later in (0i64..=2800).step_by(3) {
                let now = at(base, later);
                if !is_in_time(signed_at, now) {
                    continue;
                }
                let calls = AgentCalls::new(base - Duration::hours(1));
                assert_eq!(calls.take("k", "S", signed_at, base), Taken::Once);
                let middle = at(base, later / 2);
                calls.take("other", &format!("T{later}"), middle, middle);
                assert_ne!(
                    calls.take("k2", "S", signed_at, now),
                    Taken::Once,
                    "signed {signed} quarter-seconds from the first take, copy {later} quarter-seconds after it"
                );
                checked += 1;
            }
        }
        assert!(checked > 100_000, "{checked}");
    }
}
