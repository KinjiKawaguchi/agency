//! The plugin "node numbers" ("Node numbers" of "The plugins built into the node" in docs/protocol.md): the numbers of
//! the node as a whole, as outputs a KPI can take its numbers from. It is given those by a `NodeNumbersSource` and
//! nothing else of the node: it connects to no origin, holds no key, reads no file and nothing of any unit.
use super::development_words::Language;
use agency_core::ports::{
    BuiltInKey, BuiltInPlugin, LimitDay, NodeNumbersSource, PluginFailure, WeeklyLimit,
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
                "この数値は単位のものではなく、ノード全体のものです。いちばん上の単位に足してください。",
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
        "The share of the weekly usage limit used, from the readings this node's collector takes of its funding sources. The whole node's number, for a top unit."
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
            outputs: vec![OutputSpec {
                id: id(WEEKLY_LIMIT),
                label: "Weekly usage limit used".to_owned(),
                unit: KpiUnit::Percent,
            }],
        }
    }

    async fn read(
        &self,
        request: &ReadRequest,
        _keys: &[BuiltInKey],
    ) -> Result<Vec<u8>, PluginFailure> {
        let read = self
            .source
            .weekly_limit(&request.org, &request.unit)
            .await
            .map_err(|_| PluginFailure::Failed)?;
        let given = match &read {
            WeeklyLimit::Read(days) => numbers(days),
            WeeklyLimit::NotTheTopUnit => vec![],
        };
        let answer = json!({
            "parts": parts(&read, Language::English),
            "measures": [],
            "numbers": given,
            "translations": { "ja": parts(&read, Language::Japanese) },
        });
        serde_json::to_vec(&answer).map_err(|_| PluginFailure::Failed)
    }
}

#[cfg(test)]
mod tests;
