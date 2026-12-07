use crate::envelope::{is_past_its_life, is_within_its_life, MAX_AGE_SECONDS, MAX_AHEAD_SECONDS};
use time::Duration;

const NANOS: i64 = 1_000_000_000;

// Every age, to the nanosecond: whole seconds over all of `i64` and a fraction of a second of the same sign, with its
// count of nanoseconds in the harness's own reckoning (an `i128`, which does not go through the `time` crate).
fn any_age() -> (Duration, i128) {
    let seconds: i64 = kani::any();
    let nanos: i32 = kani::any();
    kani::assume(i64::from(nanos).abs() < NANOS);
    kani::assume(seconds == 0 || nanos == 0 || (seconds > 0) == (nanos > 0));
    let count = i128::from(seconds) * i128::from(NANOS) + i128::from(nanos);
    (Duration::new(seconds, nanos), count)
}

// The age in whole seconds, truncated toward zero, as the node reads it: 7 days and 999 ms is 7 days.
fn whole_seconds(count: i128) -> i128 {
    count / i128::from(NANOS)
}

#[kani::proof]
fn an_envelope_is_taken_exactly_within_its_life() {
    let (age, count) = any_age();
    let is_fresh = is_within_its_life(age);
    kani::cover!(is_fresh);
    kani::cover!(!is_fresh && count > 0);
    kani::cover!(!is_fresh && count < 0);
    assert_eq!(
        is_fresh,
        (-i128::from(MAX_AHEAD_SECONDS)..=i128::from(MAX_AGE_SECONDS))
            .contains(&whole_seconds(count)),
    );
    // Older than 7 days by a whole second or more, it is refused.
    if count >= (i128::from(MAX_AGE_SECONDS) + 1) * i128::from(NANOS) {
        assert!(!is_fresh);
    }
}

#[kani::proof]
fn an_envelope_is_expired_exactly_after_its_life() {
    let (age, count) = any_age();
    let is_expired = is_past_its_life(age);
    kani::cover!(is_expired);
    kani::cover!(!is_expired && count > 0);
    assert_eq!(
        is_expired,
        whole_seconds(count) > i128::from(MAX_AGE_SECONDS)
    );
    // An expired envelope is never taken.
    assert!(!(is_expired && is_within_its_life(age)));
}
