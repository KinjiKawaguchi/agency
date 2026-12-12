//! What the node remembers of the calls agent keys made, in memory: each signature it took, for as long as a signed time
//! is good (so that a copy is refused), and each key's calls of the last minute (so that a key makes at most
//! `CALLS_A_MINUTE`). A restart forgets both; a call signed before `AHEAD_SECONDS` after the node started is refused
//! instead, so that a copy taken before the restart is no good after it.
//!
//! Each key keeps at most `SIGNATURES_A_KEY` signatures, its own share: what other keys keep neither fills it nor is held
//! by it, so one key's calls never leave another key's refused.
use crate::read_auth::SKEW_SECONDS;
use agency_proto::clock::{Duration, OffsetDateTime};
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, MutexGuard};

/// How far ahead of the node's clock a call may be signed. A call the node took before a restart was signed at most
/// this far ahead of the clock then, so a node refuses calls signed earlier than this after its start.
pub const AHEAD_SECONDS: i64 = 30;

/// The most calls one key makes in a minute.
pub const CALLS_A_MINUTE: usize = 60;

/// The most signatures one key keeps: what a key at its rate takes in for as long as a signature is kept, `CALLS_A_MINUTE`
/// a minute for `SKEW_SECONDS`. A key at its share is refused until the first signature it keeps is too old to keep,
/// rather than drop one whose copy could then be taken again. The record holds this for each key granted at most, and
/// nothing for a key that makes no calls.
pub const SIGNATURES_A_KEY: usize = CALLS_A_MINUTE * (SKEW_SECONDS as usize) / 60;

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
    /// Its key keeps `SIGNATURES_A_KEY` signatures already: neither taken nor counted, so it may be sent again after the
    /// seconds given, when the first one the key keeps is too old to keep.
    PastShare(u64),
}

/// Whole seconds from `now` until `then`, rounded up, and at least 1: what a `Retry-After` says.
fn seconds_until(then: OffsetDateTime, now: OffsetDateTime) -> u64 {
    let milliseconds = (then - now).whole_milliseconds().max(1);
    u64::try_from((milliseconds + 999) / 1000).unwrap_or(1)
}

/// A signature taken: the fingerprint of the key whose call it came with, and its signed time.
struct Kept {
    key: String,
    signed_at: OffsetDateTime,
}

#[derive(Default)]
struct Seen {
    /// Each signature taken, whichever key it came with: a copy is known by the signature alone.
    signatures: HashMap<String, Kept>,
    /// Each key's calls of the last minute, by fingerprint, oldest first.
    recent: HashMap<String, VecDeque<OffsetDateTime>>,
}

impl Seen {
    fn forget_old(&mut self, now: OffsetDateTime) {
        let minute = Duration::minutes(1);
        self.signatures
            .retain(|_, kept| !is_stale(kept.signed_at, now));
        self.recent.retain(|_, calls| {
            while calls.front().is_some_and(|first| now - *first >= minute) {
                calls.pop_front();
            }
            !calls.is_empty()
        });
    }

    /// When `key` has room again: once the first signature it keeps is too old to keep. `None` while it keeps fewer than
    /// its share. Only the signatures of `key` are looked at, so what other keys keep changes nothing here.
    fn room_at(&self, key: &str) -> Option<OffsetDateTime> {
        let signed_ats: Vec<OffsetDateTime> = self
            .signatures
            .values()
            .filter(|kept| kept.key == key)
            .map(|kept| kept.signed_at)
            .collect();
        if signed_ats.len() < SIGNATURES_A_KEY {
            return None;
        }
        let first = signed_ats.into_iter().min()?;
        Some(first + Duration::seconds(SKEW_SECONDS) + Duration::milliseconds(1))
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
    /// counting, then the signature once, then the key's share to keep it in, then the count. Only a signature that
    /// checked out is offered, so only granted keys fill this, each its own share.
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
        if let Some(room_at) = seen.room_at(fingerprint) {
            return Taken::PastShare(seconds_until(room_at, now));
        }
        seen.signatures.insert(
            signature.to_owned(),
            Kept {
                key: fingerprint.to_owned(),
                signed_at,
            },
        );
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

    /// The moment of the `n`th call of a key that calls at its rate, the first at `now()`: `CALLS_A_MINUTE` calls, a
    /// millisecond apart, at the start of each minute.
    fn nth_call_at_its_rate(n: usize) -> OffsetDateTime {
        now()
            + Duration::minutes((n / CALLS_A_MINUTE) as i64)
            + Duration::milliseconds((n % CALLS_A_MINUTE) as i64)
    }

    #[test]
    fn a_key_at_its_share_is_refused_until_its_first_signature_is_too_old_and_drops_none() {
        let calls = AgentCalls::new(now());
        for n in 0..SIGNATURES_A_KEY {
            let at = nth_call_at_its_rate(n);
            assert_eq!(
                calls.take("a", &format!("s{n}"), at, at),
                Taken::Once,
                "call {n}, with {n} signatures kept"
            );
        }
        let busy = now() + seconds(250);
        assert_eq!(
            calls.take("a", "new", busy, busy),
            Taken::TooMany(50),
            "at its share and at its rate, the rate is told first"
        );
        let later = now() + seconds(SKEW_SECONDS);
        assert_eq!(
            calls.take("a", "new", later, later),
            Taken::PastShare(1),
            "its first signature is as old as it is kept, and the calls of the last minute are fewer than its rate"
        );
        assert_eq!(
            calls.take("a", "new", later, later),
            Taken::PastShare(1),
            "refused again: it was not taken"
        );
        assert_eq!(
            calls.take("a", "s0", later, later),
            Taken::Copy,
            "the first one is still known"
        );
        assert_eq!(
            calls.take("b", "other", later, later),
            Taken::Once,
            "another key is not held by it"
        );
        {
            let seen = calls.seen();
            assert_eq!(
                seen.signatures.len(),
                SIGNATURES_A_KEY + 1,
                "none dropped, and the other key's added"
            );
            assert!(!seen.signatures.contains_key("new"));
            assert_eq!(
                seen.recent["a"].len(),
                CALLS_A_MINUTE - 1,
                "a refused call is not counted: the minute holds the last burst but its first call"
            );
        }
        let room = later + Duration::milliseconds(1);
        assert_eq!(
            calls.take("a", "new", room, room),
            Taken::Once,
            "once its first one is too old"
        );
    }

    #[test]
    fn a_key_past_its_share_is_told_to_wait_until_its_first_signature_is_too_old() {
        let calls = AgentCalls::new(now());
        {
            let mut seen = calls.seen();
            for key in ["a", "b"] {
                for n in 0..SIGNATURES_A_KEY {
                    let signed_at = now() + Duration::milliseconds(n as i64);
                    let kept = Kept {
                        key: key.to_owned(),
                        signed_at,
                    };
                    seen.signatures.insert(format!("{key}{n}"), kept);
                }
            }
            let one_short = Kept {
                key: "c".to_owned(),
                signed_at: now(),
            };
            seen.signatures.insert("c0".to_owned(), one_short);
        }
        let later = now() + seconds(10);
        for key in ["a", "b"] {
            assert_eq!(
                calls.take(key, &format!("{key}-new"), later, later),
                Taken::PastShare(291),
                "until the first one the key keeps, signed 10 s before, is more than 300 s old"
            );
        }
        assert_eq!(
            calls.take("c", "c-new", later, later),
            Taken::Once,
            "a key below its share, whatever the others keep"
        );
        let seen = calls.seen();
        assert_eq!(
            seen.recent.keys().collect::<Vec<_>>(),
            ["c"],
            "a refused call is not counted"
        );
    }

    /// The size of one record that all keys together would share.
    const SHARED_RECORD: usize = 10_000;

    #[test]
    fn keys_at_full_rate_as_many_as_fill_a_record_of_ten_thousand_leave_another_keys_call_taken() {
        let calls = AgentCalls::new(now());
        let keys = SHARED_RECORD / SIGNATURES_A_KEY + 1;
        for n in 0..SIGNATURES_A_KEY {
            let at = nth_call_at_its_rate(n);
            for key in 0..keys {
                assert_eq!(
                    calls.take(&format!("k{key}"), &format!("k{key}-{n}"), at, at),
                    Taken::Once,
                    "key {key}, call {n}"
                );
            }
        }
        let later = now() + seconds(SKEW_SECONDS);
        assert!(calls.seen().signatures.len() > SHARED_RECORD);
        assert_eq!(
            calls.take("other", "o0", later, later),
            Taken::Once,
            "another key's call"
        );
        assert_eq!(
            calls.take("k0", "k0-new", later, later),
            Taken::PastShare(1),
            "a key at its share is refused for itself"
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
/// would make their copies in time again), and no key is at its share (a key at its share is refused and forgets
/// nothing early, which `a_key_at_its_share_is_refused_until_its_first_signature_is_too_old_and_drops_none`
/// checks).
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

/// A key's calls are answered by what that key did alone: whatever other keys call, in whatever order, the answers to one
/// key's calls are the ones it would have had with the node to itself. So no key's calls, at any rate, make another
/// key's refused.
///
/// Bounds: two or three keys, each calling up to 400 times, `step_ms` apart (1 ms to 3 s, with the steps that put a key at
/// its rate and at its share among them), each call signed from 299 s behind to 30 s ahead of the moment it is taken,
/// every `resend_every`th call (up to the 8th, or none) the signature of the call before it again. The signatures of
/// different keys differ, as a key's signature checks out only for that key. 128 cases from a fixed seed.
/// Assumed: the node's clock does not step back, and a signature is never the text of another key's.
#[cfg(test)]
mod key_share {
    use super::*;
    use proptest::prelude::*;
    use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
    use std::cell::Cell;

    fn now() -> OffsetDateTime {
        agency_proto::clock::parse("2026-12-03T12:00:00Z").unwrap()
    }

    /// How one key calls.
    #[derive(Clone, Debug)]
    struct Profile {
        calls: usize,
        step_ms: i64,
        ahead_ms: i64,
        resend_every: usize,
    }

    /// A call of a schedule: the key's index, the moment it is taken, its signature and the time it was signed.
    struct Scheduled {
        key: usize,
        at: OffsetDateTime,
        signature: String,
        signed_at: OffsetDateTime,
    }

    fn profile() -> impl Strategy<Value = Profile> {
        (
            prop_oneof![2 => Just(400usize), 1 => 0usize..=400],
            prop_oneof![3 => 990i64..=1100, 2 => 1i64..=3000, 1 => Just(1i64)],
            prop_oneof![
                2 => Just(0i64),
                2 => Just(AHEAD_SECONDS * 1000),
                1 => -(SKEW_SECONDS - 1) * 1000..=AHEAD_SECONDS * 1000,
            ],
            0usize..=8,
        )
            .prop_map(|(calls, step_ms, ahead_ms, resend_every)| Profile {
                calls,
                step_ms,
                ahead_ms,
                resend_every,
            })
    }

    /// Every call of every profile, in the order they are taken, a tie going to the lower key.
    fn schedule(base: OffsetDateTime, profiles: &[Profile]) -> Vec<Scheduled> {
        let mut all: Vec<Scheduled> = profiles
            .iter()
            .enumerate()
            .flat_map(|(key, profile)| {
                (0..profile.calls).map(move |n| {
                    let at = base + Duration::milliseconds(n as i64 * profile.step_ms);
                    let is_resent =
                        profile.resend_every > 0 && n > 0 && n % profile.resend_every == 0;
                    let named = if is_resent { n - 1 } else { n };
                    Scheduled {
                        key,
                        at,
                        signature: format!("key{key}-call{named}"),
                        signed_at: at + Duration::milliseconds(profile.ahead_ms),
                    }
                })
            })
            .collect();
        all.sort_by_key(|call| (call.at, call.key));
        all
    }

    /// The answers to the calls of `watched`, among those of `schedule`.
    fn answers(schedule: &[Scheduled], watched: usize) -> Vec<Taken> {
        let calls =
            AgentCalls::new(schedule.first().map_or(now(), |call| call.at) - Duration::hours(1));
        schedule
            .iter()
            .filter_map(|call| {
                let fingerprint = format!("key{}", call.key);
                let taken = calls.take(&fingerprint, &call.signature, call.signed_at, call.at);
                (call.key == watched).then_some(taken)
            })
            .collect()
    }

    #[test]
    fn a_keys_calls_are_answered_as_if_the_node_were_its_own() {
        let config = Config {
            cases: 128,
            failure_persistence: None,
            ..Config::default()
        };
        let mut runner =
            TestRunner::new_with_rng(config, TestRng::deterministic_rng(RngAlgorithm::ChaCha));
        let (past_share, too_many, copies) = (Cell::new(0u64), Cell::new(0u64), Cell::new(0u64));
        runner
            .run(&proptest::collection::vec(profile(), 2..=3), |profiles| {
                let together = schedule(now(), &profiles);
                let alone: Vec<Scheduled> = schedule(now(), &profiles[..1]);
                let with_others = answers(&together, 0);
                let on_its_own = answers(&alone, 0);
                for taken in &on_its_own {
                    match taken {
                        Taken::PastShare(_) => past_share.set(past_share.get() + 1),
                        Taken::TooMany(_) => too_many.set(too_many.get() + 1),
                        Taken::Copy => copies.set(copies.get() + 1),
                        Taken::Once => {}
                    }
                }
                prop_assert_eq!(with_others, on_its_own, "{:?}", profiles);
                Ok(())
            })
            .unwrap();
        assert!(past_share.get() > 0, "no case reached a key's share");
        assert!(too_many.get() > 0, "no case reached a key's rate");
        assert!(copies.get() > 0, "no case sent a copy");
    }
}
