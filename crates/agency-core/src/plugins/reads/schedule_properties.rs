//! Properties of the schedule of reads ("When it is read, and what is kept" of "Plugins" in docs/protocol.md; agency#1944),
//! over generated intervals, ends of the last read, kept answers and times:
//!
//! - **No read within 5 minutes of the last one's end**, failed or not, whatever interval the attachments file holds
//!   (`PUT` takes 300 to 86,400 seconds; the file may be written by hand).
//! - **A read is due exactly once its interval has passed**: the end of the last read plus the interval (never under 5
//!   minutes), or, with none since the start, the kept answer's time plus that, and at once with neither.
//! - **No read within 5 minutes of the end of the last read that ran the plugin** for the attachment's org and unit,
//!   however the attachment was made, made again or taken away since.
//! - **The reads of a node start a gap apart**, across passes: each at least `START_GAP` after the one before, and at
//!   once when the one before started at least that long ago.
//!
//! What is assumed: the node's clock (the `Clock` port) moves forward; a pass lists each attachment once.
use super::super::readings::{Readings, START_GAP};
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
        ran_ago in proptest::option::of(prop_oneof![0i64..700, (FIVE_MINUTES - 2)..(FIVE_MINUTES + 2)]),
    ) {
        let interval = every.max(FIVE_MINUTES);
        let since = last.map(|(ended, _)| ended).or(kept);
        let now = since.unwrap_or(0) + wait;
        let ran = ran_ago.map(|ago| now - ago);
        let is_past_floor = ran_ago.is_none_or(|ago| ago >= FIVE_MINUTES);
        let last_read = last.map(|(ended, failed)| LastRead {
            ended: at(ended),
            failure: failed.then_some(UnreadableReason::TimedOut),
        });
        let is_read = is_due(last_read, ran.map(at), kept.map(at), Duration::seconds(every), at(now));
        match since {
            Some(_) => prop_assert_eq!(is_read, wait >= interval && is_past_floor, "every {} wait {} ran {:?}", every, wait, ran_ago),
            None => prop_assert_eq!(is_read, is_past_floor, "nothing read and nothing kept is read at once, past the floor"),
        }
        if last.is_some() && wait < FIVE_MINUTES {
            prop_assert!(!is_read, "a read within 5 minutes of the last one's end");
        }
        if !is_past_floor {
            prop_assert!(!is_read, "a read within 5 minutes of a read that ran the plugin");
        }
    }

    #[test]
    fn the_reads_of_a_node_start_a_gap_apart_across_passes(
        passes in proptest::collection::vec((0i64..5, 0usize..=4), 1..20),
        count in 1usize..=MAX_ATTACHMENTS,
    ) {
        let readings = Readings::default();
        let (mut now, mut before): (i64, Option<OffsetDateTime>) = (0, None);
        for (index, (later, reads)) in passes.iter().enumerate() {
            now += later;
            let reads = if index == 0 { count } else { *reads };
            for _ in 0..reads {
                let start = readings.start_at(at(now));
                prop_assert!(start >= at(now), "a read starts before its pass");
                match before {
                    Some(before) => {
                        prop_assert!(start >= before + START_GAP, "{} after {}", start, before);
                        if before + START_GAP <= at(now) {
                            prop_assert_eq!(start, at(now), "a read waits with none before it for a gap");
                        }
                    }
                    None => prop_assert_eq!(start, at(now), "the first read waits"),
                }
                before = Some(start);
            }
        }
    }
}
