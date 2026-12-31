//! How a background run ended (docs/protocol.md, "Timeline", "How a run ended").
use super::*;
use agency_proto::timeline::{BackgroundRun, RunOutcome};

fn run(id: &str) -> Value {
    json!({"op": "run", "id": id, "text": "Tests"})
}

fn ran(id: &str, outcome: &str) -> Value {
    json!({"op": "ran", "id": id, "outcome": outcome})
}

fn none_runs() -> Value {
    json!({"op": "running", "runs": []})
}

/// The end of the one run there is, in minutes after noon, and how it ended.
fn end_of(timeline: &AgentTimeline) -> (Option<i64>, Option<RunOutcome>) {
    let [BackgroundRun { to, outcome, .. }] = &timeline.runs[..] else {
        panic!("not one run: {:?}", timeline.runs);
    };
    let minutes = |at: &Timestamp| (clock::parse(at.as_str()).unwrap() - minute(0)).whole_minutes();
    (to.as_ref().map(minutes), *outcome)
}

#[test]
fn a_run_ends_as_its_ran_says() {
    for (word, outcome) in [
        ("succeeded", Some(RunOutcome::Succeeded)),
        ("failed", Some(RunOutcome::Failed)),
        ("stopped", Some(RunOutcome::Stopped)),
        ("lost", None),
    ] {
        let timeline = after(&[run("r1"), ran("r1", word)]);
        assert_eq!(end_of(&timeline), (Some(1), outcome), "{word}");
    }
}

#[test]
fn a_run_nothing_is_told_of_has_no_outcome() {
    assert_eq!(end_of(&after(&[run("r1")])), (None, None));
    for end in [of("ran", "r1"), none_runs(), only("end"), only("begin")] {
        assert_eq!(end_of(&after(&[run("r1"), end])).1, None);
    }
}

#[test]
fn an_outcome_that_comes_after_the_end_is_taken_and_does_not_move_it() {
    for end in [of("ran", "r1"), none_runs(), only("end")] {
        let timeline = after(&[run("r1"), end, ran("r1", "failed")]);
        assert_eq!(end_of(&timeline), (Some(1), Some(RunOutcome::Failed)));
    }
}

#[test]
fn of_two_outcomes_the_one_of_the_lower_seq_counts() {
    let ops = [run("r1"), ran("r1", "stopped"), ran("r1", "failed")];
    assert_eq!(end_of(&after(&ops)).1, Some(RunOutcome::Stopped));
    // The first of the two arrives last.
    let record = receive(
        TimelineRecord::default(),
        "s1",
        3,
        vec![change(1, 0, ops[0].clone()), change(3, 2, ops[2].clone())],
    );
    let record = receive(record, "s1", 3, vec![change(2, 1, ops[1].clone())]);
    assert_eq!(
        end_of(&read(&record, 3)),
        (Some(1), Some(RunOutcome::Stopped))
    );
}

#[test]
fn an_outcome_waits_for_its_run_to_be_named() {
    let timeline = after(&[ran("r1", "failed"), run("r1")]);
    assert_eq!(end_of(&timeline).1, Some(RunOutcome::Failed));
}

#[test]
fn an_outcome_is_kept_with_the_run_until_it_leaves() {
    let record = session(&[run("r1"), ran("r1", "failed")]);
    let day_later = record.clone().compact(minute(DAY_OF_MINUTES));
    let again: TimelineRecord =
        serde_json::from_str(&serde_json::to_string(&day_later).unwrap()).unwrap();
    assert_eq!(
        end_of(&read(&again, DAY_OF_MINUTES)).1,
        Some(RunOutcome::Failed)
    );
    assert!(read(&record, DAY_OF_MINUTES + 2).runs.is_empty());
}

#[test]
fn a_record_of_a_release_that_knew_no_outcome_is_read() {
    let record = session(&[run("r1"), of("ran", "r1"), run("r2")]);
    let kept = record.compact(minute(DAY_OF_MINUTES + 1));
    let text = serde_json::to_string(&kept).unwrap();
    assert!(!text.contains("outcome"), "{text}");
    let again: TimelineRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(again, kept);
}
