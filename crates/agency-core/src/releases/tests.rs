use super::*;
use agency_proto::clock::UtcOffset;

fn at(raw: &str) -> OffsetDateTime {
    clock::parse(raw).unwrap()
}

fn date(raw: &str) -> Date {
    proto_date(at(&format!("{raw}T00:00:00Z")).date())
}

fn run(release: &str, first_ran_at: &str) -> ReleaseRun {
    ReleaseRun {
        release: release.into(),
        first_ran_at: first_ran_at.into(),
    }
}

/// The day the numbers are asked for.
const TODAY: &str = "2026-11-24";

/// A node that first ran these releases at these times and ran on these days, and was read today.
fn node(runs: &[(&str, &str)], days: &[&str]) -> NodeRuns {
    let mut node = last_read(runs, days);
    node.days.insert(TODAY.to_owned());
    node
}

/// The same node, not read since the last of `days`.
fn last_read(runs: &[(&str, &str)], days: &[&str]) -> NodeRuns {
    NodeRuns {
        first_ran: runs
            .iter()
            .map(|(release, at)| (release.to_string(), at.to_string()))
            .collect(),
        days: days.iter().map(|day| day.to_string()).collect(),
    }
}

fn published(releases: &[(&str, &str)]) -> BTreeMap<String, OffsetDateTime> {
    releases
        .iter()
        .map(|(release, time)| (release.to_string(), at(time)))
        .collect()
}

/// The days of November 2026 up to the 24th, as `(date, seconds, releases)`.
fn days(nodes: &[&NodeRuns], releases: &[(&str, &str)]) -> Vec<(String, u64, usize)> {
    let found = arrivals(
        nodes,
        &published(releases),
        UtcOffset::UTC,
        &date("2026-11-01"),
        &date(TODAY),
    );
    found
        .into_iter()
        .map(|day| (day.date.as_str().to_owned(), day.seconds, day.releases))
        .collect()
}

fn day(date: &str, seconds: u64, releases: usize) -> (String, u64, usize) {
    (date.to_owned(), seconds, releases)
}

const RELEASE: &[(&str, &str)] = &[("0.2.0", "2026-11-10T10:00:00Z")];

#[test]
fn a_release_arrives_when_the_last_node_that_ran_that_day_first_runs_it() {
    let first = node(&[("0.2.0", "2026-11-10T11:00:00Z")], &["2026-11-10"]);
    let last = node(&[("0.2.0", "2026-11-12T10:00:00Z")], &["2026-11-10"]);
    let away = node(&[("0.2.0", "2026-11-20T00:00:00Z")], &["2026-11-19"]);
    let found = days(&[&first, &last, &away], RELEASE);
    assert_eq!(found, [day("2026-11-12", 2 * 86_400, 1)]);
}

#[test]
fn it_has_not_arrived_while_a_node_that_ran_that_day_has_not_run_it_or_cannot_say() {
    let has_it = node(&[("0.2.0", "2026-11-10T11:00:00Z")], &["2026-11-10"]);
    let older = node(&[("0.1.0", "2026-11-01T00:00:00Z")], &["2026-11-10"]);
    let silent = node(&[], &["2026-11-10"]);
    assert!(days(&[&has_it, &older], RELEASE).is_empty());
    assert!(days(&[&has_it, &silent], RELEASE).is_empty());
    assert!(days(&[&node(&[], &[])], RELEASE).is_empty());
    assert!(days(&[&has_it, &last_read(&[], &[])], RELEASE).is_empty());
}

#[test]
fn a_skipped_release_arrived_when_a_later_one_first_ran() {
    let skipped = node(
        &[
            ("0.1.0", "2026-11-01T00:00:00Z"),
            ("0.10.0", "2026-11-11T10:00:00Z"),
        ],
        &["2026-11-10"],
    );
    // The later one came out on a day the node is not known to have run, so only the skipped one is timed.
    let releases = [RELEASE[0], ("0.10.0", "2026-11-09T09:00:00Z")];
    let found = days(&[&skipped], &releases);
    assert_eq!(found, [day("2026-11-11", 86_400, 1)]);
}

#[test]
fn what_a_node_says_may_be_cut_short_of_the_release_and_then_tells_nothing() {
    let later: Vec<(String, String)> = (3..13)
        .map(|n| (format!("0.{n}.0"), "2026-11-15T00:00:00Z".to_owned()))
        .collect();
    let runs: Vec<(&str, &str)> = later.iter().map(|(a, b)| (&a[..], &b[..])).collect();
    let listed = later.iter().map(|(a, _)| (&a[..], "2026-11-14T00:00:00Z"));
    let releases: Vec<(&str, &str)> = listed.chain(RELEASE.iter().copied()).collect();
    assert!(days(&[&node(&runs, &["2026-11-10"])], &releases).is_empty());
    // One fewer is all it has run, so its first of them is when it got the release.
    let found = days(&[&node(&runs[1..], &["2026-11-10"])], &releases);
    assert_eq!(found.len(), 1);
}

#[test]
fn a_day_has_the_median_of_the_releases_that_arrived_on_it() {
    let releases = [
        ("0.2.0", "2026-11-10T10:00:00Z"),
        ("0.3.0", "2026-11-10T11:00:00Z"),
        ("0.4.0", "2026-11-10T11:30:00Z"),
    ];
    let runs = [
        ("0.2.0", "2026-11-10T10:10:00Z"),
        ("0.3.0", "2026-11-10T11:01:00Z"),
        ("0.4.0", "2026-11-10T12:30:00Z"),
    ];
    let found = days(&[&node(&runs, &["2026-11-10"])], &releases);
    assert_eq!(found, [day("2026-11-10", 600, 3)]);
}

#[test]
fn only_finished_days_of_the_window_are_given_and_no_time_is_below_nothing() {
    let today = node(&[("0.2.0", "2026-11-24T00:00:00Z")], &["2026-11-10"]);
    assert!(days(&[&today], RELEASE).is_empty());
    let long_ago = [("0.2.0", "2026-10-31T10:00:00Z")];
    let old = node(&[("0.2.0", "2026-10-31T11:00:00Z")], &["2026-10-31"]);
    assert!(days(&[&old], &long_ago).is_empty());
    let early = node(&[("0.2.0", "2026-11-10T09:00:00Z")], &["2026-11-10"]);
    assert_eq!(days(&[&early], RELEASE), [day("2026-11-10", 0, 1)]);
}

#[test]
fn a_node_keeps_the_first_time_of_a_release_and_the_latest_releases_and_days() {
    let first = NodeRuns::default().with(&[run("0.2.0", "a")], &date("2026-11-10"));
    let again = first.with(&[run("0.2.0", "b"), run("nope", "c")], &date("2026-11-10"));
    assert_eq!(again, first);
    let many: Vec<ReleaseRun> = (0..50).map(|n| run(&format!("0.{n}.0"), "a")).collect();
    let kept = first.with(&many, &date("2026-11-11"));
    assert_eq!(kept.first_ran.len(), RUNS_KEPT);
    assert!(kept.first_ran.contains_key("0.49.0") && !kept.first_ran.contains_key("0.9.0"));
    let told = latest(&kept.first_ran, MAX_RELEASE_RUNS);
    let releases: Vec<&str> = told.iter().map(|run| run.release.as_str()).collect();
    assert_eq!(
        (releases.len(), releases[0], releases[9]),
        (10, "0.40.0", "0.49.0")
    );
    let mut long = first;
    let start = at("2026-01-01T00:00:00Z");
    for n in 0..50 {
        let day = proto_date((start + agency_proto::clock::Duration::days(n)).date());
        long = long.with(&[], &day);
    }
    assert_eq!(long.days.len(), DAYS_KEPT);
    assert!(long.days.contains("2026-11-10"), "the latest days are kept");
    assert!(!long.days.contains("2026-01-01"));
}

#[test]
fn a_day_is_given_only_once_every_node_was_read_after_it() {
    let here = node(&[("0.2.0", "2026-11-10T11:00:00Z")], &["2026-11-10"]);
    let run = [("0.2.0", "2026-11-10T10:30:00Z")];
    // Read on the day itself: it may run another release before the day ends.
    let there = last_read(&run, &["2026-11-10"]);
    assert!(days(&[&here, &there], RELEASE).is_empty());
    let there = last_read(&run, &["2026-11-10", "2026-11-11"]);
    assert_eq!(
        days(&[&here, &there], RELEASE),
        [day("2026-11-10", 3600, 1)]
    );
}

#[test]
fn a_day_waits_while_a_release_first_run_on_it_has_no_date() {
    let releases = [
        ("0.2.0", "2026-11-10T10:00:00Z"),
        ("0.3.0", "2026-11-12T10:00:00Z"),
    ];
    let runs = [
        ("0.2.0", "2026-11-10T11:00:00Z"),
        ("0.3.0", "2026-11-12T11:00:00Z"),
        ("0.4.0", "2026-11-12T23:00:00Z"),
    ];
    let ran = node(&runs, &["2026-11-10", "2026-11-12"]);
    assert_eq!(days(&[&ran], &releases), [day("2026-11-10", 3600, 1)]);
}

#[test]
fn days_are_held_back_once_a_node_was_not_read_for_a_whole_day() {
    let held = |days: &[&str]| {
        is_held(
            &[&node(&[], &[]), &last_read(&[], days)],
            &date("2026-11-23"),
        )
    };
    assert!(!held(&["2026-11-23"]), "read yesterday");
    assert!(held(&["2026-11-22"]));
    assert!(held(&[]), "never read");
}
