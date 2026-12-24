use super::*;
use agency_proto::Timestamp;

fn reading(at: &str, used: u32) -> UsageReading {
    UsageReading {
        at: Timestamp::parse(at).unwrap(),
        seven_day: used,
        resets_at: Timestamp::parse("2026-11-27T00:00:00Z").unwrap(),
    }
}

fn days(sources: &[Vec<UsageReading>], offset_hours: i8) -> Vec<(String, u32)> {
    let offset = UtcOffset::from_hms(offset_hours, 0, 0).unwrap();
    let today = Date::parse("2026-11-24").unwrap();
    highest_by_day(sources, offset, &today)
        .into_iter()
        .map(|day| (day.date.as_str().to_owned(), day.percent))
        .collect()
}

fn on(date: &str, percent: u32) -> (String, u32) {
    (date.to_owned(), percent)
}

#[test]
fn a_day_is_its_last_reading_even_when_an_earlier_one_was_higher() {
    let source = vec![
        reading("2026-11-22T01:00:00Z", 90),
        reading("2026-11-22T23:00:00Z", 10),
        reading("2026-11-23T12:00:00Z", 20),
    ];
    assert_eq!(
        days(&[source], 0),
        [on("2026-11-22", 10), on("2026-11-23", 20)]
    );
}

#[test]
fn a_day_is_the_highest_of_the_sources_that_read_it() {
    let one = vec![
        reading("2026-11-22T12:00:00Z", 30),
        reading("2026-11-23T12:00:00Z", 40),
    ];
    let other = vec![reading("2026-11-22T12:00:00Z", 55)];
    assert_eq!(
        days(&[one, other], 0),
        [on("2026-11-22", 55), on("2026-11-23", 40)]
    );
}

#[test]
fn today_is_not_a_finished_day_and_a_day_is_the_nodes_time_zones() {
    let source = vec![
        reading("2026-11-23T14:00:00Z", 1),
        reading("2026-11-23T16:00:00Z", 2),
    ];
    assert_eq!(
        days(std::slice::from_ref(&source), 0),
        [on("2026-11-23", 2)]
    );
    // Nine hours ahead, the second reading is on the 24th, which is not over.
    assert_eq!(days(&[source], 9), [on("2026-11-23", 1)]);
    assert!(days(&[], 0).is_empty());
}
