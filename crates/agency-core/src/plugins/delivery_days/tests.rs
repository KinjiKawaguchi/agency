use super::*;

fn day(raw: &str) -> Date {
    Date::parse(raw).unwrap()
}

fn numbers(dates: &[&str]) -> Vec<DayNumbers> {
    dates
        .iter()
        .map(|date| DayNumbers {
            date: day(date),
            new_features_merged: 0,
            new_feature_pr_lead_median_seconds: None,
            pr_lead_median_seconds: None,
            main_red_seconds: 0,
            cost_per_merged_pr_usd: None,
        })
        .collect()
}

/// The margin day, three finished days and today.
fn read() -> Vec<DayNumbers> {
    numbers(&[
        "2026-11-20",
        "2026-11-21",
        "2026-11-22",
        "2026-11-23",
        "2026-11-24",
    ])
}

fn dates(today: &str, read_on: Option<&str>) -> Vec<String> {
    let read_on = read_on.map(day);
    finished(read(), &day(today), read_on.as_ref())
        .iter()
        .map(|one| one.date.as_str().to_owned())
        .collect()
}

#[test]
fn neither_the_margin_day_nor_today_is_given() {
    assert_eq!(
        dates("2026-11-24", None),
        ["2026-11-21", "2026-11-22", "2026-11-23"]
    );
    assert_eq!(
        dates("2026-11-24", Some("2026-11-24")),
        ["2026-11-21", "2026-11-22", "2026-11-23"]
    );
}

#[test]
fn a_day_that_was_not_over_when_the_source_was_read_is_not_given() {
    assert_eq!(
        dates("2026-11-24", Some("2026-11-23")),
        ["2026-11-21", "2026-11-22"]
    );
}
