//! The record of the last priority decision applied to each ticket (`prioritized.json`): kept for the replay
//! window of an envelope and dropped after it, as the applied ids are.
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

fn record(data: &DataDir, target: &str, at: &str, now: &str) {
    data.record_prioritized(&id("acme"), &id("app"), target, at, now)
        .unwrap();
}

fn last(data: &DataDir, target: &str) -> Option<String> {
    data.last_prioritized(&id("acme"), &id("app"), target)
}

#[test]
fn a_record_is_kept_for_each_ticket_of_each_team() {
    let (_dir, data) = store();
    record(&data, "app#1", MADE, MADE);
    assert_eq!(last(&data, "app#1").as_deref(), Some(MADE));
    assert_eq!(last(&data, "app#2"), None);
    assert_eq!(
        data.last_prioritized(&id("acme"), &id("other"), "app#1"),
        None,
        "another team's ticket of the same name is another ticket"
    );
    record(
        &data,
        "app#1",
        "2026-11-24T12:30:00Z",
        "2026-11-24T12:30:00Z",
    );
    assert_eq!(
        last(&data, "app#1").as_deref(),
        Some("2026-11-24T12:30:00Z")
    );
}

#[test]
fn a_record_is_dropped_only_after_the_replay_window_to_the_second() {
    for (now, kept) in [
        ("2026-12-01T12:05:00Z", true),
        ("2026-12-01T12:05:01Z", false),
        ("2026-12-10T12:00:00Z", false),
    ] {
        let (_dir, data) = store();
        record(&data, "app#1", MADE, MADE);
        record(&data, "app#2", now, now);
        assert_eq!(last(&data, "app#1").is_some(), kept, "{now}");
        assert_eq!(last(&data, "app#2").as_deref(), Some(now), "{now}");
    }
}
