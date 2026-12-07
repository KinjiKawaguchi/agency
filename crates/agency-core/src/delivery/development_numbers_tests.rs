use super::*;
use agency_proto::clock::{self, OffsetDateTime, UtcOffset};
use agency_proto::Date;

fn at(raw: &str) -> OffsetDateTime {
    clock::parse(raw).unwrap()
}

/// Asked at noon on 2026-11-24 in UTC: the window is 2026-11-18 to 2026-11-24.
fn now() -> OffsetDateTime {
    at("2026-11-24T12:00:00Z")
}

fn pull_request(title: &str, opened: &str, merged: &str) -> MergedPullRequest {
    MergedPullRequest {
        repo: "acme/app".into(),
        number: 1,
        title: title.into(),
        body: String::new(),
        opened_at: at(opened),
        merged_at: at(merged),
        first_commit_at: None,
        has_issue: false,
        issue_started_at: None,
        closes_incident: false,
        work_type: None,
        board: vec![],
    }
}

/// A pull request merged at `merged` after `hours` open.
fn merged_after(hours: i64, merged: &str) -> MergedPullRequest {
    let end = at(merged);
    let start = end - clock::Duration::hours(hours);
    pull_request("fix: something", &clock::format(start), &clock::format(end))
}

fn cost(day: &str, usd: f64) -> (Date, f64) {
    (Date::parse(day).unwrap(), usd)
}

fn numbers(
    days: u32,
    pull_requests: &[MergedPullRequest],
    cost_by_day: &[(Date, f64)],
) -> DevelopmentNumbers {
    numbers_with_usage(days, pull_requests, cost_by_day, true)
}

fn numbers_with_usage(
    days: u32,
    pull_requests: &[MergedPullRequest],
    cost_by_day: &[(Date, f64)],
    is_usage_known: bool,
) -> DevelopmentNumbers {
    development_numbers(
        &Input {
            now: now(),
            offset: UtcOffset::UTC,
            days,
            pull_requests,
            runs: &[],
            cost_by_day,
        },
        is_usage_known,
    )
}

#[test]
fn the_window_is_the_last_seven_days_today_included() {
    assert_eq!(WINDOW_DAYS, 7);
    let first_day = merged_after(1, "2026-11-18T00:00:00Z");
    let before_it = merged_after(1, "2026-11-17T23:59:59Z");
    let today = merged_after(1, "2026-11-24T11:00:00Z");
    let counted = numbers(7, &[before_it, first_day, today], &[]);
    assert_eq!(counted.merges, 2);
}

#[test]
fn the_window_is_not_the_one_the_caller_asks_for() {
    let old = merged_after(1, "2026-11-10T10:00:00Z");
    let recent = merged_after(1, "2026-11-23T10:00:00Z");
    for days in [1, 30, 90] {
        assert_eq!(numbers(days, &[old.clone(), recent.clone()], &[]).merges, 1);
    }
}

#[test]
fn the_time_to_ship_is_the_median_of_opened_to_merged() {
    let leads = [
        merged_after(1, "2026-11-20T10:00:00Z"),
        merged_after(2, "2026-11-21T10:00:00Z"),
        merged_after(10, "2026-11-22T10:00:00Z"),
        // Outside the window, and long: it moves no median.
        merged_after(500, "2026-11-01T10:00:00Z"),
    ];
    assert_eq!(numbers(7, &leads, &[]).median_seconds_to_ship, Some(7200));
    let two = [
        merged_after(1, "2026-11-20T10:00:00Z"),
        merged_after(3, "2026-11-21T10:00:00Z"),
    ];
    assert_eq!(numbers(7, &two, &[]).median_seconds_to_ship, Some(7200));
}

#[test]
fn the_cost_per_item_shares_the_window_cost_over_the_merged_pull_requests_reverts_too() {
    let items = [
        merged_after(1, "2026-11-20T10:00:00Z"),
        merged_after(1, "2026-11-21T10:00:00Z"),
        pull_request(
            "Revert \"fix: something\"",
            "2026-11-22T09:00:00Z",
            "2026-11-22T09:30:00Z",
        ),
    ];
    let costs = [
        cost("2026-11-20", 10.0),
        cost("2026-11-23", 20.0),
        // Before the window: not part of it.
        cost("2026-11-17", 1000.0),
    ];
    let week = numbers(7, &items, &costs);
    assert_eq!(week.merges, 3);
    assert_eq!(week.cost_per_item_usd, Some(10.0));
}

#[test]
fn the_cost_is_rounded_to_the_cent() {
    let items = [
        merged_after(1, "2026-11-20T10:00:00Z"),
        merged_after(1, "2026-11-21T10:00:00Z"),
        merged_after(1, "2026-11-22T10:00:00Z"),
    ];
    let week = numbers(7, &items, &[cost("2026-11-20", 10.0)]);
    assert_eq!(week.cost_per_item_usd, Some(3.33));
}

#[test]
fn a_team_with_no_merge_has_no_time_and_no_cost_not_a_zero() {
    let week = numbers(7, &[], &[cost("2026-11-20", 42.0)]);
    assert_eq!(
        week,
        DevelopmentNumbers {
            merges: 0,
            median_seconds_to_ship: None,
            cost_per_item_usd: None,
        }
    );
}

#[test]
fn a_merge_of_every_kind_is_counted_once() {
    let titles = [
        "feat: a",
        "fix: b",
        "refactor: c",
        "docs: d",
        "test: e",
        "chore: f",
        "release 0.1.0",
        "Revert \"feat: a\"",
    ];
    let items: Vec<MergedPullRequest> = titles
        .iter()
        .map(|title| pull_request(title, "2026-11-22T09:00:00Z", "2026-11-22T10:00:00Z"))
        .collect();
    assert_eq!(numbers(7, &items, &[]).merges, 8);
}

#[test]
fn a_team_whose_usage_is_not_known_has_no_cost_though_it_merged() {
    let items = [merged_after(1, "2026-11-20T10:00:00Z")];
    let week = numbers_with_usage(7, &items, &[], false);
    assert_eq!(week.merges, 1);
    assert_eq!(week.cost_per_item_usd, None);
    // The same merge with usage that is known and a cost of 0 has a cost of 0.
    let free = numbers_with_usage(7, &items, &[], true);
    assert_eq!(free.cost_per_item_usd, Some(0.0));
}
