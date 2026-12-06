//! Properties of the schedule of reads ("When it is read, and what is kept" of "Plugins" in docs/protocol.md; agency#1944),
//! over generated intervals, ends of the last read, kept answers and times:
//!
//! - **No read within 5 minutes of the last one's end**, failed or not, whatever interval the attachments file holds
//!   (`PUT` takes 300 to 86,400 seconds; the file may be written by hand).
//! - **A read is due exactly once its interval has passed**: the end of the last read plus the interval (never under 5
//!   minutes), or, with none since the start, the kept answer's time plus that, and at once with neither.
//! - **The reads of one pass start a gap apart**: the first at once, each next at least `START_GAP` after the one
//!   before.
//!
//! What is assumed: the node's clock (the `Clock` port) moves forward; a pass lists each attachment once.
use super::*;
use agency_proto::plugin::MAX_ATTACHMENTS;
use proptest::prelude::*;

const FIVE_MINUTES: i64 = 300;

fn at(seconds: i64) -> OffsetDateTime {
    OffsetDateTime::UNIX_EPOCH + Duration::seconds(seconds)
}

/// An interval as `PUT` takes it, or one written by hand outside that, often at the edges.
fn every() -> impl Strategy<Value = i64> {
    prop_oneof![
        Just(0i64),
        Just(1),
        Just(FIVE_MINUTES - 1),
        Just(FIVE_MINUTES),
        Just(FIVE_MINUTES + 1),
        Just(86_400),
        0i64..200_000,
    ]
}

/// The last read since the start: none, or its end and whether it failed.
fn last() -> impl Strategy<Value = Option<(i64, bool)>> {
    proptest::option::of((0i64..1_000_000, any::<bool>()))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    #[test]
    fn a_read_is_due_exactly_once_its_interval_never_under_five_minutes_has_passed(
        every in every(),
        last in last(),
        kept in proptest::option::of(0i64..1_000_000),
        wait in prop_oneof![0i64..400_000, (FIVE_MINUTES - 2)..(FIVE_MINUTES + 2)],
    ) {
        let interval = every.max(FIVE_MINUTES);
        let since = last.map(|(ended, _)| ended).or(kept);
        let now = since.unwrap_or(0) + wait;
        let last_read = last.map(|(ended, failed)| LastRead {
            ended: at(ended),
            failure: failed.then_some(UnreadableReason::TimedOut),
        });
        let is_read = is_due(last_read, kept.map(at), Duration::seconds(every), at(now));
        match since {
            Some(_) => prop_assert_eq!(is_read, wait >= interval, "every {} wait {}", every, wait),
            None => prop_assert!(is_read, "nothing read and nothing kept is read at once"),
        }
        if last.is_some() && wait < FIVE_MINUTES {
            prop_assert!(!is_read, "a read within 5 minutes of the last one's end");
        }
    }

    #[test]
    fn the_reads_of_one_pass_start_a_gap_apart_the_first_at_once(count in 1usize..=MAX_ATTACHMENTS) {
        let starts: Vec<std::time::Duration> = (0..count).map(starts_after).collect();
        prop_assert_eq!(starts[0], std::time::Duration::ZERO);
        for pair in starts.windows(2) {
            prop_assert!(pair[1] >= pair[0] + START_GAP, "{:?}", pair);
        }
    }
}
