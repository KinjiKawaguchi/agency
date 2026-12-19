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
    /// How many sessions ran on each source, by source id; a source not named has no `sessions`. `forecast_of_node`
    /// fills in what the node's teams say for a source the caller gave no count for.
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

/// The forecast of this node's own sources now. A source the caller gave no count for (`Ask::running`) has the count
/// the node's teams give from their members (`members`); a caller's count for a source wins.
pub async fn forecast_of_node(
    node: &crate::node::Node,
    ask: &Ask,
) -> Result<Vec<Forecast>, String> {
    let sources = own_sources(node)?;
    let counted = if needs_the_runtimes(ask, &sources) {
        counted_by_teams(node).await
    } else {
        None
    };
    forecast(
        &sources,
        node.funding(),
        &ask_with(ask, counted, &sources),
        node.now(),
    )
}

/// The node's sources, with the threshold its home org's entry gives them (`own_node::funding_sources`).
fn own_sources(node: &crate::node::Node) -> Result<Vec<crate::config::FundingConfig>, String> {
    let config = node.config();
    let entry =
        crate::own_node::load_own_entry(&config, node.store()).map_err(|error| error.message)?;
    Ok(crate::own_node::funding_sources(&config, entry.as_ref()))
}

/// Whether some source that has a forecast has no count of the caller, so that the teams' runtimes are asked.
fn needs_the_runtimes(ask: &Ask, sources: &[FundingConfig]) -> bool {
    sources
        .iter()
        .any(|source| source.collector.is_some() && !ask.running.contains_key(source.id.as_str()))
}

/// How many members work on each source, from the runtime of every team this node hosts, added up. Nothing when
/// any team does not answer (or its runtime does not report members): a sum without it would be too low, and a count
/// that is not known is never shown as a number.
async fn counted_by_teams(node: &crate::node::Node) -> Option<BTreeMap<String, u32>> {
    let teams = node.served_teams().teams;
    let answers =
        futures_util::future::join_all(teams.iter().map(|team| node.runtime().members(team))).await;
    let mut counted = BTreeMap::new();
    for answer in answers {
        for (source, count) in answer.ok()?.working_by_source() {
            *counted.entry(source).or_insert(0) += count;
        }
    }
    Some(counted)
}

/// `ask`, with the teams' count for each source of this node that the caller gave none for. A source the node does
/// not have is another node's, and is left out.
fn ask_with(ask: &Ask, counted: Option<BTreeMap<String, u32>>, sources: &[FundingConfig]) -> Ask {
    let mut running = ask.running.clone();
    for (source, count) in counted.into_iter().flatten() {
        if sources.iter().any(|one| one.id.as_str() == source) {
            running.entry(source).or_insert(count);
        }
    }
    Ask {
        running,
        ..ask.clone()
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
        let standing = format!("{id} is at {used}% and rises {per_hour}% an hour");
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
        format!("{standing}; {reaching}{carried}")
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
mod tests;
