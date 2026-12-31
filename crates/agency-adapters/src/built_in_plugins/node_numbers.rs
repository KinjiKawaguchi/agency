//! The plugin "node numbers" ("Node numbers" of "The plugins built into the node" in docs/protocol.md): the numbers of
//! the node as a whole, as outputs a KPI can take its numbers from. It is given those by a `NodeNumbersSource` and
//! nothing else of the node: it connects to no origin, holds no key, reads no file and nothing of any unit.
use super::development_words::{time_words, Language};
use agency_core::ports::{
    ArrivalDay, BuiltInKey, BuiltInPlugin, LimitDay, NodeNumbersSource, PluginFailure,
    ReleaseArrivals, WeeklyLimit,
};
use agency_proto::explanation::Part;
use agency_proto::outcome::KpiUnit;
use agency_proto::plugin::{Description, OutputSpec, PluginNumber, ReadRequest, PROTOCOL};
use agency_proto::target::TargetValue;
use agency_proto::Id;
use async_trait::async_trait;
use serde_json::json;
use std::sync::Arc;

pub const ID: &str = "agency-node";
const WEEKLY_LIMIT: &str = "weekly-limit-used";
const RELEASE_ARRIVAL: &str = "release-arrival-seconds";

pub struct NodeNumbersPlugin {
    source: Arc<dyn NodeNumbersSource>,
}

impl NodeNumbersPlugin {
    pub fn new(source: Arc<dyn NodeNumbersSource>) -> Self {
        Self { source }
    }
}

fn id(raw: &str) -> Id {
    Id::parse(raw).expect("an id of this plugin is written as an id")
}

fn numbers(days: &[LimitDay]) -> Vec<PluginNumber> {
    days.iter()
        .filter_map(|day| {
            Some(PluginNumber {
                output: id(WEEKLY_LIMIT),
                date: day.date.clone(),
                value: TargetValue::parse(&day.percent.to_string()).ok()?,
            })
        })
        .collect()
}

fn arrival_numbers(arrivals: &ReleaseArrivals) -> Vec<PluginNumber> {
    let (ReleaseArrivals::Read(days) | ReleaseArrivals::Held(days)) = arrivals else {
        return vec![];
    };
    days.iter()
        .filter_map(|day| {
            Some(PluginNumber {
                output: id(RELEASE_ARRIVAL),
                date: day.date.clone(),
                value: TargetValue::parse(&day.seconds.to_string()).ok()?,
            })
        })
        .collect()
}

/// The output of the releases' arrival when what it takes to tell could not be read, or later days are held back.
fn unread_outputs(arrivals: &ReleaseArrivals) -> Vec<Id> {
    match arrivals {
        ReleaseArrivals::NotRead | ReleaseArrivals::Held(_) => vec![id(RELEASE_ARRIVAL)],
        ReleaseArrivals::Read(_) | ReleaseArrivals::NotTheTopUnit => vec![],
    }
}

/// The last day releases arrived on, or why none is known.
fn arrival_parts(arrivals: &ReleaseArrivals, language: Language) -> Vec<Part> {
    let days: &[ArrivalDay] = match arrivals {
        ReleaseArrivals::Read(days) | ReleaseArrivals::Held(days) => days,
        ReleaseArrivals::NotRead => {
            return text(
                "How long releases took to reach your nodes could not be read.",
                "release がノードに届くまでの時間は、読み取れませんでした。",
                language,
            )
        }
        // The panel says it once, for the limit.
        ReleaseArrivals::NotTheTopUnit => return vec![],
    };
    let Some(latest) = days.last() else {
        return text(
            "No release is known to have reached your nodes yet.",
            "ノードに届いたと分かる release は、まだありません。",
            language,
        );
    };
    let date = latest.date.as_str();
    let (title, columns, row) = match language {
        Language::English => (
            format!("Releases that reached your nodes on {date}"),
            ["Releases", "Median time from a release"],
            latest.releases.to_string(),
        ),
        Language::Japanese => (
            format!("{date} にノードに届いた release"),
            ["release の数", "公開からの時間の中央値"],
            latest.releases.to_string(),
        ),
    };
    vec![Part::Table {
        title: Some(title),
        columns: columns.map(str::to_owned).to_vec(),
        rows: vec![vec![row, time_words(latest.seconds, language)]],
        recommended: None,
        tones: None,
    }]
}

fn text(english: &str, japanese: &str, language: Language) -> Vec<Part> {
    let text = match language {
        Language::English => english,
        Language::Japanese => japanese,
    };
    vec![Part::Text {
        title: None,
        text: text.to_owned(),
        tone: None,
    }]
}

/// The panel: the last finished day that has a reading, or why there is no number.
fn parts(read: &WeeklyLimit, language: Language) -> Vec<Part> {
    let days = match read {
        WeeklyLimit::Read(days) => days,
        WeeklyLimit::NotTheTopUnit => {
            return text(
                "This number is the whole node's, not a unit's. Attach this plugin to a top unit.",
                "この数値はチームのものではなく、ノード全体のものです。いちばん上のチームに足してください。",
                language,
            )
        }
    };
    let Some(latest) = days.last() else {
        return text(
            "No reading of a finished day yet.",
            "終わった日の読み取りは、まだありません。",
            language,
        );
    };
    let date = latest.date.as_str();
    let (title, columns, row) = match language {
        Language::English => (
            format!("The numbers of {date}"),
            ["Number", "Value"],
            "Weekly usage limit used",
        ),
        Language::Japanese => (
            format!("{date} の数値"),
            ["項目", "値"],
            "使った週の枠の割合",
        ),
    };
    vec![Part::Table {
        title: Some(title),
        columns: columns.map(str::to_owned).to_vec(),
        rows: vec![vec![row.to_owned(), format!("{}%", latest.percent)]],
        recommended: None,
        tones: None,
    }]
}

#[async_trait]
impl BuiltInPlugin for NodeNumbersPlugin {
    fn id(&self) -> Id {
        id(ID)
    }

    fn label(&self) -> &str {
        "Node numbers"
    }

    fn reads(&self) -> &str {
        "The share of the weekly usage limit used, from the readings this node's collector takes of its funding sources, and how long releases of Agency took to reach your nodes, from when they first ran them and GitHub's dates of the releases. The whole node's numbers, for a top unit."
    }

    fn key_count(&self) -> usize {
        0
    }

    fn describe(&self) -> Description {
        Description {
            plugins: vec![PROTOCOL.to_owned()],
            version: Some("1".to_owned()),
            settings: vec![],
            rules: vec![],
            outputs: vec![
                OutputSpec {
                    id: id(WEEKLY_LIMIT),
                    label: "Weekly usage limit used".to_owned(),
                    unit: KpiUnit::Percent,
                },
                OutputSpec {
                    id: id(RELEASE_ARRIVAL),
                    label: "Time from a release to your nodes".to_owned(),
                    unit: KpiUnit::Seconds,
                },
            ],
        }
    }

    async fn read(
        &self,
        request: &ReadRequest,
        _keys: &[BuiltInKey],
    ) -> Result<Vec<u8>, PluginFailure> {
        let (read, arrivals) = futures_util::future::join(
            self.source.weekly_limit(&request.org, &request.unit),
            self.source.release_arrivals(&request.org, &request.unit),
        )
        .await;
        let read = read.map_err(|_| PluginFailure::Failed)?;
        let arrivals = arrivals.map_err(|_| PluginFailure::Failed)?;
        let mut given = match &read {
            WeeklyLimit::Read(days) => numbers(days),
            WeeklyLimit::NotTheTopUnit => vec![],
        };
        given.extend(arrival_numbers(&arrivals));
        let panel = |language| {
            let mut shown = parts(&read, language);
            shown.extend(arrival_parts(&arrivals, language));
            shown
        };
        let answer = json!({
            "parts": panel(Language::English),
            "measures": [],
            "numbers": given,
            "unread": unread_outputs(&arrivals),
            "translations": { "ja": panel(Language::Japanese) },
        });
        serde_json::to_vec(&answer).map_err(|_| PluginFailure::Failed)
    }
}

#[cfg(test)]
mod tests;
