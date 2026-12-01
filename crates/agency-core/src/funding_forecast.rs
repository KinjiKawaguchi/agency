//! Where each funding source is going: how fast its 7-day window fills, when it would reach its threshold at that
//! rate, whether that is before the window resets, and how many sessions it can carry until then. The lead decides
//! how many members run from this, so that a source does not cross its threshold in the middle of the week.
//!
//! The rate is the node's own readings of the window (`FundingSource::readings`) over the last hours: the use at the
//! last reading less the use at the first, over the time between. A source with no readings of that span has a use
//! and a reset time and no rate; nothing here guesses one.
use crate::config::{FundingConfig, Tool};
use crate::funding_pick::{entries, seven_day_now};
use crate::ports::{FundingSource, UsageReading};
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::{Id, Timestamp};
use serde::Serialize;
use std::collections::BTreeMap;

/// How far back the rate looks unless the caller says otherwise.
pub const DEFAULT_LOOKBACK: Duration = Duration::hours(6);
/// The shortest span of readings a rate is worked out from. The use is a whole percent, so a rate over less says
/// more of the rounding than of the work.
pub const SHORTEST_SPAN: Duration = Duration::hours(1);
/// A reading belongs to the window being forecast when its reset time is this close to that window's.
const SAME_WINDOW: Duration = Duration::hours(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ForecastState {
    /// There is a rate.
    Ok,
    /// Its usage cannot be read now (see `Listed::unknown`).
    Unknown,
    /// The readings do not span an hour yet, so there is no rate.
    NotEnoughReadings,
}

/// What a source can carry until its window resets, from the sessions that run on it now.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sessions {
    pub running: u32,
    /// What one of them uses, in percent of the window an hour.
    pub percent_per_hour: f64,
    /// How many sessions like these fit between now and the reset without passing the threshold, those running
    /// now included.
    pub can_carry: u32,
    /// `can_carry` less `running`: how many more can start, and below 0 how many too many run.
    pub more: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Forecast {
    pub source: Id,
    pub tool: Tool,
    pub seven_day_threshold: u32,
    pub state: ForecastState,
    /// The 7-day window's use now, in percent; not when `state` is `unknown`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub used: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resets_at: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hours_to_reset: Option<f64>,
    /// Percent of the window an hour, over the last `rate_hours` hours.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percent_per_hour: Option<f64>,
    /// The hours the rate was worked out over: from the first reading to the last.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_hours: Option<f64>,
    /// When the window reaches its threshold at that rate; not when it is there already or the use is not rising.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reaches_threshold_at: Option<Timestamp>,
    /// Whether that is before the reset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reaches_threshold_before_reset: Option<bool>,
    /// The use at the reset at that rate, in percent; it can pass 100.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub used_at_reset: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sessions: Option<Sessions>,
    /// The forecast in a sentence.
    pub summary: String,
}

/// What the caller asks of a forecast.
#[derive(Clone, Debug)]
pub struct Ask {
    pub tool: Option<Tool>,
    /// How far back the rate looks.
    pub lookback: Duration,
    /// How many sessions run on each source now, by source id; a source not named has no `sessions`.
    pub running: BTreeMap<String, u32>,
}

impl Default for Ask {
    fn default() -> Self {
        Self {
            tool: None,
            lookback: DEFAULT_LOOKBACK,
            running: BTreeMap::new(),
        }
    }
}

/// A forecast for each source that has a collector, in order.
pub fn forecast(
    sources: &[FundingConfig],
    usage: &dyn FundingSource,
    ask: &Ask,
    now: OffsetDateTime,
) -> Result<Vec<Forecast>, String> {
    let known: Vec<&str> = sources.iter().map(|source| source.id.as_str()).collect();
    if let Some(unknown) = ask.running.keys().find(|id| !known.contains(&id.as_str())) {
        return Err(format!("no funding source \"{unknown}\""));
    }
    Ok(entries(sources, ask.tool)?
        .into_iter()
        .map(|(config, listed)| {
            let (windows, read_at) = usage.usage(config);
            let window = seven_day_now(&windows, read_at.as_ref(), now);
            let readings = usage.readings(config);
            let running = ask.running.get(listed.source.as_str()).copied();
            let one = Source {
                id: listed.source,
                tool: listed.tool,
                threshold: listed.seven_day_threshold,
            };
            one.forecast(window, &readings, ask.lookback, running, now)
        })
        .collect())
}

struct Source {
    id: Id,
    tool: Tool,
    threshold: u32,
}

/// The rate of use, in percent an hour, and the hours it was worked out over.
struct Rate {
    per_hour: f64,
    hours: f64,
}

fn hours(span: Duration) -> f64 {
    span.as_seconds_f64() / 3600.0
}

fn rounded(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// The rate over the readings of the window that ends at `resets_at`, taken in the `lookback` before `now`.
fn rate_of(
    readings: &[UsageReading],
    resets_at: OffsetDateTime,
    lookback: Duration,
    now: OffsetDateTime,
) -> Option<Rate> {
    let mut within: Vec<(OffsetDateTime, u32)> = readings
        .iter()
        .filter_map(|reading| {
            let at = clock::parse(reading.at.as_str())?;
            let ends = clock::parse(reading.resets_at.as_str())?;
            let in_time = at <= now && now - at <= lookback;
            let same_window = (ends - resets_at).abs() <= SAME_WINDOW;
            (in_time && same_window).then_some((at, reading.seven_day))
        })
        .collect();
    within.sort();
    let (first, last) = (within.first()?, within.last()?);
    let span = last.0 - first.0;
    if span < SHORTEST_SPAN {
        return None;
    }
    let gained = f64::from(last.1) - f64::from(first.1);
    Some(Rate {
        per_hour: (gained / hours(span)).max(0.0),
        hours: hours(span),
    })
}

fn at_text(at: OffsetDateTime) -> String {
    clock::format(at)
}

impl Source {
    fn forecast(
        &self,
        window: Option<(u32, OffsetDateTime)>,
        readings: &[UsageReading],
        lookback: Duration,
        running: Option<u32>,
        now: OffsetDateTime,
    ) -> Forecast {
        let Some((used, resets_at)) = window else {
            let summary = format!("the usage of {} cannot be read", self.id);
            return self.empty(ForecastState::Unknown, summary);
        };
        let to_reset = hours(resets_at - now);
        let mut forecast = Forecast {
            used: Some(used),
            resets_at: Timestamp::parse(&at_text(resets_at)).ok(),
            hours_to_reset: Some(rounded(to_reset)),
            ..self.empty(ForecastState::NotEnoughReadings, String::new())
        };
        let Some(rate) = rate_of(readings, resets_at, lookback, now) else {
            forecast.summary = format!(
                "{} is at {used}% of its 7-day window, which resets at {}; the readings do not span an hour yet, so there is no rate",
                forecast.source,
                at_text(resets_at)
            );
            return forecast;
        };
        forecast.state = ForecastState::Ok;
        forecast.percent_per_hour = Some(rounded(rate.per_hour));
        forecast.rate_hours = Some(rounded(rate.hours));
        forecast.used_at_reset = Some((f64::from(used) + rate.per_hour * to_reset).round() as u32);
        self.reaching(&mut forecast, used, resets_at, &rate, now);
        forecast.sessions =
            running.and_then(|running| sessions(running, used, self.threshold, &rate, to_reset));
        forecast.summary = self.say(&forecast);
        forecast
    }

    /// When the threshold is reached at `rate`, and whether before the reset.
    fn reaching(
        &self,
        forecast: &mut Forecast,
        used: u32,
        resets_at: OffsetDateTime,
        rate: &Rate,
        now: OffsetDateTime,
    ) {
        if used >= self.threshold || rate.per_hour <= 0.0 {
            return;
        }
        let left = f64::from(self.threshold - used);
        let at = now + Duration::seconds_f64(left / rate.per_hour * 3600.0);
        forecast.reaches_threshold_at = Timestamp::parse(&at_text(at)).ok();
        forecast.reaches_threshold_before_reset = Some(at < resets_at);
    }

    fn say(&self, forecast: &Forecast) -> String {
        let (Some(used), Some(per_hour), Some(resets_at)) = (
            forecast.used,
            forecast.percent_per_hour,
            forecast.resets_at.as_ref(),
        ) else {
            return String::new();
        };
        let id = &self.id;
        let threshold = self.threshold;
        let head = format!("{id} is at {used}% and rises {per_hour}% an hour");
        let reaching = match (
            &forecast.reaches_threshold_at,
            forecast.reaches_threshold_before_reset,
        ) {
            _ if used >= threshold => format!("it is past its {threshold}% threshold already"),
            (Some(at), Some(true)) => {
                format!(
                    "at this rate it reaches {threshold}% at {at}, before the reset at {resets_at}"
                )
            }
            (Some(at), _) => {
                format!(
                    "at this rate it reaches {threshold}% at {at}, after the reset at {resets_at}"
                )
            }
            (None, _) => format!(
                "at this rate it does not reach {threshold}% before the reset at {resets_at}"
            ),
        };
        let carried = forecast
            .sessions
            .as_ref()
            .map_or_else(String::new, |sessions| {
                format!(
                    "; it can carry {} sessions until the reset ({} more than the {} running)",
                    sessions.can_carry, sessions.more, sessions.running
                )
            });
        format!("{head}; {reaching}{carried}")
    }

    fn empty(&self, state: ForecastState, summary: String) -> Forecast {
        Forecast {
            source: self.id.clone(),
            tool: self.tool,
            seven_day_threshold: self.threshold,
            state,
            used: None,
            resets_at: None,
            hours_to_reset: None,
            percent_per_hour: None,
            rate_hours: None,
            reaches_threshold_at: None,
            reaches_threshold_before_reset: None,
            used_at_reset: None,
            sessions: None,
            summary,
        }
    }
}

/// What the sessions that run now say of how many fit: one uses the rate over the running ones, and the room until
/// the threshold is spent at that over the hours to the reset. Nothing for no session running, or a use that is not
/// rising (what one costs is not known then).
fn sessions(
    running: u32,
    used: u32,
    threshold: u32,
    rate: &Rate,
    to_reset: f64,
) -> Option<Sessions> {
    if running == 0 || rate.per_hour <= 0.0 || to_reset <= 0.0 {
        return None;
    }
    let each = rate.per_hour / f64::from(running);
    let room = f64::from(threshold.saturating_sub(used));
    let can_carry = (room / (each * to_reset)).floor() as u32;
    Some(Sessions {
        running,
        percent_per_hour: rounded(each),
        can_carry,
        more: i64::from(can_carry) - i64::from(running),
    })
}

#[cfg(test)]
mod tests {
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
}
