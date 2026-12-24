use super::*;
use agency_proto::{EnvelopeId, EnvelopeKind};

fn line(asked: Option<&str>, applied: &str) -> AppliedDecision {
    AppliedDecision {
        id: EnvelopeId::from_bytes([0; 16]),
        applied_at: applied.into(),
        asked_at: asked.map(str::to_owned),
        kind: EnvelopeKind::Answer,
        target: "r-1".into(),
        member: Id::parse("alice").unwrap(),
        device: Id::parse("d-1").unwrap(),
        answered_for: None,
        text: None,
        choice: None,
    }
}

/// The day, median and count of each day of 2026-11-22 and 23 in `lines`, `offset_hours` ahead of UTC.
fn days(lines: &[AppliedDecision], offset_hours: i8) -> Vec<(String, u64, u32)> {
    let offset = UtcOffset::from_hms(offset_hours, 0, 0).unwrap();
    let first = Date::parse("2026-11-22").unwrap();
    let today = Date::parse("2026-11-24").unwrap();
    by_day(lines, offset, &first, &today)
        .into_iter()
        .map(|day| {
            let date = day.date.as_str().to_owned();
            (date, day.wait.median_seconds, day.wait.decisions)
        })
        .collect()
}

fn on(date: &str, seconds: u64, decisions: u32) -> (String, u64, u32) {
    (date.to_owned(), seconds, decisions)
}

#[test]
fn a_day_is_the_median_of_applied_minus_asked() {
    let lines = [
        line(Some("2026-11-23T08:00:00Z"), "2026-11-23T08:01:00Z"),
        line(Some("2026-11-23T08:00:00Z"), "2026-11-23T09:00:00Z"),
        line(Some("2026-11-22T12:00:00Z"), "2026-11-23T12:00:00Z"),
    ];
    assert_eq!(days(&lines, 0), [on("2026-11-23", 3_600, 3)]);
}

#[test]
fn a_line_without_a_known_wait_is_left_out_and_never_counted_as_none() {
    let lines = [
        line(None, "2026-11-23T08:00:00Z"),
        line(Some("2026-11-23T09:00:01Z"), "2026-11-23T09:00:00Z"),
        line(Some("not a time"), "2026-11-23T09:00:00Z"),
        line(Some("2026-11-23T09:00:00Z"), "2026-11-23T09:10:00Z"),
        line(None, "2026-11-22T08:00:00Z"),
    ];
    assert_eq!(days(&lines, 0), [on("2026-11-23", 600, 1)]);
}

#[test]
fn only_finished_days_from_the_first_count_in_the_nodes_time_zone() {
    let at = |applied: &str| line(Some("2026-11-20T00:00:00Z"), applied);
    let lines = [
        at("2026-11-21T23:00:00Z"),
        at("2026-11-23T16:00:00Z"),
        at("2026-11-24T01:00:00Z"),
    ];
    let dates = |offset| -> Vec<String> { days(&lines, offset).into_iter().map(|d| d.0).collect() };
    assert_eq!(dates(0), ["2026-11-23"]);
    // Nine hours ahead, the first line is on the 22nd, and the second on the 24th, which is not over.
    assert_eq!(dates(9), ["2026-11-22"]);
}
