use super::*;
use crate::config::UsageCollector;
use agency_proto::client::{FundingKind, UsageWindow, UsageWindowName};
use std::collections::HashMap;

const NOW: &str = "2026-11-24T12:00:00Z";
const FRESH: &str = "2026-11-24T11:55:00Z";
const RESET: &str = "2026-11-27T00:00:00Z";

#[derive(Default)]
struct Usage {
    windows: HashMap<String, (Vec<UsageWindow>, Option<Timestamp>)>,
    readings: HashMap<String, Vec<UsageReading>>,
}

impl FundingSource for Usage {
    fn usage(&self, source: &FundingConfig) -> (Vec<UsageWindow>, Option<Timestamp>) {
        self.windows
            .get(source.id.as_str())
            .cloned()
            .unwrap_or_default()
    }

    fn readings(&self, source: &FundingConfig) -> Vec<UsageReading> {
        self.readings
            .get(source.id.as_str())
            .cloned()
            .unwrap_or_default()
    }
}

fn claude(id: &str, threshold: Option<u32>) -> FundingConfig {
    FundingConfig {
        id: Id::parse(id).unwrap(),
        label: id.into(),
        kind: FundingKind::Subscription,
        usage_file: None,
        collector: Some(UsageCollector::Claude {
            config_dir: None,
            session_config_dir: None,
            renew: true,
            command: None,
        }),
        seven_day_threshold: threshold,
    }
}

fn stamp(text: &str) -> Timestamp {
    Timestamp::parse(text).unwrap()
}

/// The source `id` reads `used` percent now, and its window ends at `RESET`.
fn at(usage: &mut Usage, id: &str, used: u32) {
    let window = UsageWindow {
        name: UsageWindowName::SevenDay,
        length_hours: 168,
        utilization: used,
        resets_at: stamp(RESET),
        forecast: None,
    };
    usage
        .windows
        .insert(id.into(), (vec![window], Some(stamp(FRESH))));
}

fn reading(usage: &mut Usage, id: &str, at: &str, used: u32, resets_at: &str) {
    usage
        .readings
        .entry(id.into())
        .or_default()
        .push(UsageReading {
            at: stamp(at),
            seven_day: used,
            resets_at: stamp(resets_at),
        });
}

fn forecasted(sources: &[FundingConfig], usage: &Usage, ask: &Ask) -> Vec<Forecast> {
    forecast(sources, usage, ask, clock::parse(NOW).unwrap()).unwrap()
}

/// A source at `used` percent that gained 10 in the last 2 hours: 5 percent an hour.
fn rising(used: u32) -> Usage {
    let mut usage = Usage::default();
    at(&mut usage, "a", used);
    reading(&mut usage, "a", "2026-11-24T10:00:00Z", used - 10, RESET);
    reading(&mut usage, "a", "2026-11-24T12:00:00Z", used, RESET);
    usage
}

#[test]
fn says_when_the_threshold_comes_at_the_rate_and_that_it_is_before_the_reset() {
    let found = &forecasted(&[claude("a", None)], &rising(50), &Ask::default())[0];
    assert_eq!(found.state, ForecastState::Ok);
    assert_eq!(found.used, Some(50));
    assert_eq!(found.percent_per_hour, Some(5.0));
    assert_eq!(found.rate_hours, Some(2.0));
    assert_eq!(found.hours_to_reset, Some(60.0));
    assert_eq!(
        found.reaches_threshold_at,
        Some(stamp("2026-11-24T18:00:00Z")),
        "30 percent more at 5 an hour is 6 hours"
    );
    assert_eq!(found.reaches_threshold_before_reset, Some(true));
    assert_eq!(found.used_at_reset, Some(350), "it can pass 100");
    assert_eq!(
        found.summary,
        "a is at 50% and rises 5% an hour; at this rate it reaches 80% at 2026-11-24T18:00:00Z, before the reset at 2026-11-27T00:00:00Z"
    );
}

#[test]
fn a_threshold_after_the_reset_says_after() {
    let mut usage = Usage::default();
    at(&mut usage, "a", 50);
    reading(&mut usage, "a", "2026-11-24T08:00:00Z", 49, RESET);
    reading(&mut usage, "a", "2026-11-24T12:00:00Z", 50, RESET);
    let found = &forecasted(&[claude("a", None)], &usage, &Ask::default())[0];
    assert_eq!(
        found.percent_per_hour,
        Some(0.3),
        "a quarter an hour, shown to a tenth"
    );
    assert_eq!(found.reaches_threshold_before_reset, Some(false));
    assert!(
        found.summary.contains("after the reset"),
        "{}",
        found.summary
    );
    assert_eq!(found.used_at_reset, Some(65));
}

#[test]
fn a_use_that_is_not_rising_never_reaches_it_and_one_past_it_is_past() {
    let mut usage = Usage::default();
    at(&mut usage, "a", 50);
    reading(&mut usage, "a", "2026-11-24T10:00:00Z", 50, RESET);
    reading(&mut usage, "a", "2026-11-24T12:00:00Z", 50, RESET);
    let found = &forecasted(&[claude("a", None)], &usage, &Ask::default())[0];
    assert_eq!(
        (found.percent_per_hour, found.reaches_threshold_at.clone()),
        (Some(0.0), None)
    );
    assert_eq!(found.reaches_threshold_before_reset, None);
    assert_eq!(found.used_at_reset, Some(50));
    assert!(
        found.summary.contains("does not reach 80%"),
        "{}",
        found.summary
    );

    let past = &forecasted(&[claude("a", None)], &rising(85), &Ask::default())[0];
    assert_eq!(past.reaches_threshold_at, None);
    assert!(
        past.summary.contains("past its 80% threshold already"),
        "{}",
        past.summary
    );
    let at_it = &forecasted(&[claude("a", None)], &rising(80), &Ask::default())[0];
    assert!(
        at_it.summary.contains("already"),
        "at the threshold is past it"
    );
    assert_eq!(
        at_it.reaches_threshold_at, None,
        "it is there, not on its way"
    );
    let under = &forecasted(&[claude("a", None)], &rising(79), &Ask::default())[0];
    assert!(under.reaches_threshold_at.is_some());
}

#[test]
fn a_use_that_fell_is_a_rate_of_nothing_and_not_a_negative_one() {
    // A window that was reset between two readings (the reset time moved by under an hour) reads lower.
    let mut usage = Usage::default();
    at(&mut usage, "a", 45);
    reading(&mut usage, "a", "2026-11-24T10:00:00Z", 50, RESET);
    reading(&mut usage, "a", "2026-11-24T12:00:00Z", 45, RESET);
    let found = &forecasted(&[claude("a", None)], &usage, &Ask::default())[0];
    assert_eq!(found.percent_per_hour, Some(0.0));
    assert_eq!(found.reaches_threshold_at, None);
}

#[test]
fn no_rate_from_readings_that_do_not_span_an_hour_or_that_are_none() {
    let mut usage = Usage::default();
    at(&mut usage, "a", 50);
    reading(&mut usage, "a", "2026-11-24T11:01:00Z", 49, RESET);
    reading(&mut usage, "a", "2026-11-24T12:00:00Z", 50, RESET);
    at(&mut usage, "b", 10);
    let sources = [claude("a", None), claude("b", None)];
    let found = forecasted(&sources, &usage, &Ask::default());
    for one in &found {
        assert_eq!(
            one.state,
            ForecastState::NotEnoughReadings,
            "{}",
            one.source
        );
        assert_eq!(one.percent_per_hour, None);
        assert!(one.used.is_some() && one.resets_at.is_some());
        assert!(one.summary.contains("no rate"), "{}", one.summary);
    }
    reading(&mut usage, "a", "2026-11-24T10:59:00Z", 48, RESET);
    let found = forecasted(&sources, &usage, &Ask::default());
    assert_eq!(
        found[0].state,
        ForecastState::Ok,
        "an hour and a minute is enough"
    );
    assert_eq!(found[0].rate_hours, Some(1.0));
    let mut exact = Usage::default();
    at(&mut exact, "a", 50);
    reading(&mut exact, "a", "2026-11-24T11:00:00Z", 49, RESET);
    reading(&mut exact, "a", "2026-11-24T12:00:00Z", 50, RESET);
    let found = forecasted(&sources[..1], &exact, &Ask::default());
    assert_eq!(
        found[0].state,
        ForecastState::Ok,
        "an hour exactly is enough"
    );
}

#[test]
fn a_reading_dated_after_now_is_not_used() {
    let mut usage = rising(50);
    reading(&mut usage, "a", "2026-11-24T13:00:00Z", 90, RESET);
    let found = &forecasted(&[claude("a", None)], &usage, &Ask::default())[0];
    assert_eq!(
        found.percent_per_hour,
        Some(5.0),
        "the clock of a reading was wrong"
    );
}

#[test]
fn a_threshold_that_falls_on_the_reset_is_not_before_it() {
    // 5 an hour from 50 to 80 is 6 hours, and the window ends in 6.
    let mut usage = rising(50);
    let ends = "2026-11-24T18:00:00Z";
    usage.windows.get_mut("a").unwrap().0[0].resets_at = stamp(ends);
    for one in usage.readings.get_mut("a").unwrap() {
        one.resets_at = stamp(ends);
    }
    let found = &forecasted(&[claude("a", None)], &usage, &Ask::default())[0];
    assert_eq!(found.reaches_threshold_at, Some(stamp(ends)));
    assert_eq!(found.reaches_threshold_before_reset, Some(false));
}

#[test]
fn readings_of_another_window_or_older_than_the_lookback_are_not_the_rate() {
    let mut usage = Usage::default();
    at(&mut usage, "a", 20);
    // The window before this one: high use, ending a week earlier.
    reading(
        &mut usage,
        "a",
        "2026-11-24T09:00:00Z",
        95,
        "2026-11-20T00:00:00Z",
    );
    reading(&mut usage, "a", "2026-11-24T10:00:00Z", 10, RESET);
    // Older than 6 hours.
    reading(&mut usage, "a", "2026-11-24T04:00:00Z", 0, RESET);
    reading(&mut usage, "a", "2026-11-24T12:00:00Z", 20, RESET);
    let found = &forecasted(&[claude("a", None)], &usage, &Ask::default())[0];
    assert_eq!(found.percent_per_hour, Some(5.0), "10 to 20 over 2 hours");
    let wider = Ask {
        lookback: Duration::hours(8),
        ..Ask::default()
    };
    let found = &forecasted(&[claude("a", None)], &usage, &wider)[0];
    assert_eq!(found.percent_per_hour, Some(2.5), "0 to 20 over 8 hours");
    assert_eq!(found.rate_hours, Some(8.0));
    let jitter = "2026-11-27T00:00:30Z";
    reading(&mut usage, "a", "2026-11-24T11:00:00Z", 15, jitter);
    let found = &forecasted(&[claude("a", None)], &usage, &Ask::default())[0];
    assert_eq!(
        found.state,
        ForecastState::Ok,
        "a reset time that moved by seconds is the same window"
    );
}

#[test]
fn a_source_that_cannot_be_read_has_no_forecast() {
    let mut usage = Usage::default();
    at(&mut usage, "stale", 50);
    usage.windows.get_mut("stale").unwrap().1 = Some(stamp("2026-11-24T11:29:00Z"));
    let sources = [claude("stale", None), claude("none", None)];
    for one in forecasted(&sources, &usage, &Ask::default()) {
        assert_eq!(one.state, ForecastState::Unknown, "{}", one.source);
        assert_eq!(one.used, None);
        assert!(one.summary.contains("cannot be read"), "{}", one.summary);
    }
}

#[test]
fn works_out_how_many_sessions_fit_from_the_ones_running() {
    // 5 percent an hour over 5 sessions is 1 an hour each; 60 hours to the reset, 30 percent of room.
    let ask = Ask {
        running: BTreeMap::from([("a".to_owned(), 5)]),
        ..Ask::default()
    };
    let found = &forecasted(&[claude("a", None)], &rising(50), &ask)[0];
    let sessions = found.sessions.as_ref().unwrap();
    assert_eq!(sessions.percent_per_hour, 1.0);
    assert_eq!(
        (sessions.running, sessions.can_carry, sessions.more),
        (5, 0, -5)
    );
    assert!(
        found
            .summary
            .ends_with("it can carry 0 sessions until the reset (-5 more than the 5 running)"),
        "{}",
        found.summary
    );

    // The same rate over 1 session, and a reset 10 hours off: 5 an hour, 50 percent of room.
    let mut usage = rising(30);
    usage.windows.get_mut("a").unwrap().0[0].resets_at = stamp("2026-11-24T22:00:00Z");
    for reading in usage.readings.get_mut("a").unwrap() {
        reading.resets_at = stamp("2026-11-24T22:00:00Z");
    }
    let ask = Ask {
        running: BTreeMap::from([("a".to_owned(), 1)]),
        ..Ask::default()
    };
    let found = &forecasted(&[claude("a", Some(80))], &usage, &ask)[0];
    let sessions = found.sessions.as_ref().unwrap();
    assert_eq!(sessions.percent_per_hour, 5.0);
    assert_eq!(
        (sessions.can_carry, sessions.more),
        (1, 0),
        "50 percent of room, 5 an hour for 10 hours is 1 session"
    );
    let found = &forecasted(&[claude("a", Some(100))], &usage, &ask)[0];
    let sessions = found.sessions.as_ref().unwrap();
    assert_eq!(
        (sessions.can_carry, sessions.more),
        (1, 0),
        "70 percent of room is still one and a bit"
    );
    // 4 sessions at 5 an hour is 1.25 each; 70 percent of room over 10 hours fits 5.
    let ask = Ask {
        running: BTreeMap::from([("a".to_owned(), 4)]),
        ..Ask::default()
    };
    let sessions = forecasted(&[claude("a", Some(100))], &usage, &ask)[0]
        .sessions
        .clone()
        .unwrap();
    assert_eq!(
        (sessions.percent_per_hour, sessions.can_carry, sessions.more),
        (1.3, 5, 1),
        "1.25 is shown to a tenth, and 70 over 12.5 is 5.6"
    );
}

fn counted(pairs: &[(&str, u32)]) -> Option<BTreeMap<String, u32>> {
    Some(
        pairs
            .iter()
            .map(|(source, count)| ((*source).to_owned(), *count))
            .collect(),
    )
}

#[test]
fn the_runtimes_count_fills_in_the_sources_the_caller_gave_no_count_for() {
    let sources = [claude("a", None), claude("b", None)];
    let ask = Ask {
        running: BTreeMap::from([("a".to_owned(), 7)]),
        ..Ask::default()
    };
    let merged = ask_with(&ask, counted(&[("a", 2), ("b", 3)]), &sources);
    assert_eq!(
        merged.running,
        BTreeMap::from([("a".to_owned(), 7), ("b".to_owned(), 3)]),
        "the caller's count for a wins, the runtimes' for b stands"
    );
}

#[test]
fn a_source_this_node_does_not_have_is_left_out_of_what_the_runtimes_counted() {
    // A member that runs on another node's source is named in the list; asking for it would refuse the forecast.
    let merged = ask_with(
        &Ask::default(),
        counted(&[("a", 1), ("elsewhere", 4)]),
        &[claude("a", None)],
    );
    assert_eq!(merged.running, BTreeMap::from([("a".to_owned(), 1)]));
    assert!(forecast(
        &[claude("a", None)],
        &rising(50),
        &merged,
        clock::parse(NOW).unwrap()
    )
    .is_ok());
}

#[test]
fn no_count_from_the_runtimes_leaves_what_the_caller_gave_as_it_is() {
    let ask = Ask {
        running: BTreeMap::from([("a".to_owned(), 7)]),
        ..Ask::default()
    };
    let merged = ask_with(&ask, None, &[claude("a", None), claude("b", None)]);
    assert_eq!(merged.running, ask.running);
}

#[test]
fn the_runtimes_are_asked_only_when_a_source_has_no_count_of_the_caller() {
    let sources = [claude("a", None), claude("b", None)];
    let mut ask = Ask::default();
    assert!(needs_the_runtimes(&ask, &sources), "no source has a count");
    ask.running.insert("a".to_owned(), 1);
    assert!(needs_the_runtimes(&ask, &sources), "b has none");
    ask.running.insert("b".to_owned(), 1);
    assert!(
        !needs_the_runtimes(&ask, &sources),
        "the caller counted both"
    );
    let mut unread = claude("c", None);
    unread.collector = None;
    assert!(
        !needs_the_runtimes(&ask, &[claude("a", None), unread]),
        "a source with no collector has no forecast to count for"
    );
}

#[test]
fn says_nothing_of_sessions_without_a_running_count_or_a_rising_use() {
    let found = &forecasted(&[claude("a", None)], &rising(50), &Ask::default())[0];
    assert_eq!(found.sessions, None);
    let none = Ask {
        running: BTreeMap::from([("a".to_owned(), 0)]),
        ..Ask::default()
    };
    assert_eq!(
        forecasted(&[claude("a", None)], &rising(50), &none)[0].sessions,
        None
    );
    let mut flat = Usage::default();
    at(&mut flat, "a", 50);
    reading(&mut flat, "a", "2026-11-24T10:00:00Z", 50, RESET);
    reading(&mut flat, "a", "2026-11-24T12:00:00Z", 50, RESET);
    let some = Ask {
        running: BTreeMap::from([("a".to_owned(), 3)]),
        ..Ask::default()
    };
    assert_eq!(
        forecasted(&[claude("a", None)], &flat, &some)[0].sessions,
        None
    );
}

#[test]
fn refuses_a_running_count_for_a_source_that_is_not_there() {
    let ask = Ask {
        running: BTreeMap::from([("nope".to_owned(), 2)]),
        ..Ask::default()
    };
    let refused = forecast(
        &[claude("a", None)],
        &Usage::default(),
        &ask,
        clock::parse(NOW).unwrap(),
    );
    assert_eq!(refused.unwrap_err(), "no funding source \"nope\"");
}

#[test]
fn leaves_out_a_source_without_a_collector_and_one_of_another_tool() {
    let mut other = claude("b", None);
    other.collector = None;
    let codex = FundingConfig {
        collector: Some(UsageCollector::Codex {
            codex_home: None,
            session_codex_home: None,
            command: None,
        }),
        ..claude("c", None)
    };
    let sources = [claude("a", None), other, codex];
    let all = forecasted(&sources, &Usage::default(), &Ask::default());
    let ids: Vec<&str> = all.iter().map(|one| one.source.as_str()).collect();
    assert_eq!(ids, ["a", "c"]);
    let only = Ask {
        tool: Some(Tool::Codex),
        ..Ask::default()
    };
    assert_eq!(forecasted(&sources, &Usage::default(), &only).len(), 1);
}

#[test]
fn answers_json_with_the_names_a_reader_uses() {
    let ask = Ask {
        running: BTreeMap::from([("a".to_owned(), 5)]),
        ..Ask::default()
    };
    let found = forecasted(&[claude("a", None)], &rising(50), &ask);
    let json = serde_json::to_value(&found[0]).unwrap();
    for name in [
        "source",
        "tool",
        "sevenDayThreshold",
        "state",
        "used",
        "resetsAt",
        "hoursToReset",
        "percentPerHour",
        "rateHours",
        "reachesThresholdAt",
        "reachesThresholdBeforeReset",
        "usedAtReset",
        "sessions",
        "summary",
    ] {
        assert!(json.get(name).is_some(), "{name}: {json}");
    }
    assert_eq!(json["state"], "ok");
    assert_eq!(json["sessions"]["canCarry"], 0);
    let unknown = forecasted(&[claude("z", None)], &Usage::default(), &Ask::default());
    let json = serde_json::to_value(&unknown[0]).unwrap();
    assert_eq!(json["state"], "unknown");
    assert!(json.get("used").is_none() && json.get("percentPerHour").is_none());
}

#[test]
fn the_spans_the_rate_is_worked_out_over_are_pinned() {
    // The screen's words and the reader's trust rest on these three: how far back it looks, the least span a rate is worked out from, and how close
    // a reset time must be to belong to the window. A change of one is a change of what a forecast says, so it fails here and is read by a person.
    assert_eq!(DEFAULT_LOOKBACK, Duration::hours(6));
    assert_eq!(SHORTEST_SPAN, Duration::hours(1));
    assert_eq!(SAME_WINDOW, Duration::hours(1));
}
