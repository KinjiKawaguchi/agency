//! The record of the last `setStatus` and `assign` applied to each task (`task-changes.json`): one for each
//! kind, task and team, kept for the replay window of an envelope and dropped after it.
use agency_adapters::files::DataDir;
use agency_core::ports::AppliedLog;
use agency_proto::Id;
use tempfile::TempDir;

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn store() -> (TempDir, DataDir) {
    let dir = TempDir::new().unwrap();
    let data = DataDir::new(dir.path().join("node"));
    (dir, data)
}

const MADE: &str = "2026-11-24T12:00:00Z";

fn record(data: &DataDir, op: &str, target: &str, at: &str, now: &str) {
    data.record_task_change(&id("acme"), &id("app"), op, target, at, now)
        .unwrap();
}

fn last(data: &DataDir, team: &str, op: &str, target: &str) -> Option<String> {
    data.last_task_change(&id("acme"), &id(team), op, target)
        .unwrap()
}

#[test]
fn a_record_is_kept_for_each_kind_of_each_task_of_each_team() {
    let (_dir, data) = store();
    record(&data, "setStatus", "app#1", MADE, MADE);
    assert_eq!(
        last(&data, "app", "setStatus", "app#1").as_deref(),
        Some(MADE)
    );
    assert_eq!(last(&data, "app", "assign", "app#1"), None);
    assert_eq!(last(&data, "app", "setStatus", "app#2"), None);
    assert_eq!(last(&data, "other", "setStatus", "app#1"), None);
}

#[test]
fn a_record_is_dropped_only_after_the_replay_window_to_the_second() {
    for (now, kept) in [
        ("2026-12-01T12:05:00Z", true),
        ("2026-12-01T12:05:01Z", false),
    ] {
        let (_dir, data) = store();
        record(&data, "assign", "app#1", MADE, MADE);
        record(&data, "assign", "app#2", now, now);
        assert_eq!(
            last(&data, "app", "assign", "app#1").is_some(),
            kept,
            "{now}"
        );
    }
}

#[test]
fn a_record_that_cannot_be_read_is_an_error_and_is_not_written_over() {
    let (dir, data) = store();
    record(&data, "assign", "app#1", MADE, MADE);
    let path = dir.path().join("node/task-changes.json");
    let broken = "{ not a record of tasks";
    std::fs::write(&path, broken).unwrap();

    assert!(data
        .last_task_change(&id("acme"), &id("app"), "assign", "app#1")
        .is_err());
    assert!(data
        .record_task_change(&id("acme"), &id("app"), "assign", "app#2", MADE, MADE)
        .is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), broken);
}
