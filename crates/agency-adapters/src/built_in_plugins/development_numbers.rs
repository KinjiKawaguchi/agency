//! The plugin "development numbers" ("Development numbers" of "The plugins built into the node" in docs/protocol.md):
//! the merges, the median time to ship and the cost per item of the teams of a unit over the last 7 days. It is given
//! those by a `DevelopmentSource` and nothing else of the node: it connects to no origin, holds no key and reads no
//! file. One read gives its parts in English and in Japanese from the same numbers, and its measures once.
use super::development_words::{parts, Language};
use agency_core::ports::{
    BuiltInKey, BuiltInPlugin, DevelopmentSource, PluginFailure, TeamNumbers, TeamReading,
};
use agency_proto::plugin::{
    Description, Measure, ReadRequest, RuleKind, RuleSpec, RuleUnit, PROTOCOL,
};
use agency_proto::target::TargetValue;
use agency_proto::Id;
use async_trait::async_trait;
use serde_json::json;
use std::sync::Arc;

pub const ID: &str = "agency-development-numbers";
const MERGES: &str = "merges";
const SHIP_SECONDS: &str = "ship-seconds";

pub struct DevelopmentNumbersPlugin {
    source: Arc<dyn DevelopmentSource>,
}

impl DevelopmentNumbersPlugin {
    pub fn new(source: Arc<dyn DevelopmentSource>) -> Self {
        Self { source }
    }
}

fn id(raw: &str) -> Id {
    Id::parse(raw).expect("an id of this plugin is written as an id")
}

fn value(number: u64) -> TargetValue {
    TargetValue::parse(&number.to_string()).expect("a whole number is a target value")
}

/// The measures of the unit: given only when every team was read and has the number, so that a rule is never kept by
/// a unit one of whose teams could break it.
fn measures(teams: &[TeamNumbers]) -> Vec<Measure> {
    let read: Vec<_> = teams
        .iter()
        .filter_map(|team| match &team.reading {
            TeamReading::Read(numbers) => Some(numbers),
            _ => None,
        })
        .collect();
    if teams.is_empty() || read.len() != teams.len() {
        return vec![];
    }
    let merges = Measure {
        id: id(MERGES),
        value: value(read.iter().map(|one| u64::from(one.merges)).sum()),
    };
    let slowest = read
        .iter()
        .map(|one| one.median_seconds_to_ship)
        .collect::<Option<Vec<u64>>>()
        .and_then(|medians| medians.into_iter().max());
    std::iter::once(merges)
        .chain(slowest.map(|seconds| Measure {
            id: id(SHIP_SECONDS),
            value: value(seconds),
        }))
        .collect()
}

#[async_trait]
impl BuiltInPlugin for DevelopmentNumbersPlugin {
    fn id(&self) -> Id {
        id(ID)
    }

    fn label(&self) -> &str {
        "Development numbers"
    }

    fn reads(&self) -> &str {
        "The merges, the median time to ship and the cost per item of the unit's teams over the last 7 days, from this node's own evaluation."
    }

    fn key_count(&self) -> usize {
        0
    }

    fn describe(&self) -> Description {
        Description {
            plugins: vec![PROTOCOL.to_owned()],
            version: Some("1".to_owned()),
            settings: vec![],
            rules: vec![
                RuleSpec {
                    id: id("merges-at-least"),
                    label: "Merges at least".to_owned(),
                    kind: RuleKind::AtLeast,
                    measure: id(MERGES),
                    unit: RuleUnit::Count,
                    default: None,
                },
                RuleSpec {
                    id: id("ship-time-at-most"),
                    label: "Median time to ship at most".to_owned(),
                    kind: RuleKind::AtMost,
                    measure: id(SHIP_SECONDS),
                    unit: RuleUnit::Seconds,
                    default: None,
                },
            ],
        }
    }

    async fn read(
        &self,
        request: &ReadRequest,
        _keys: &[BuiltInKey],
    ) -> Result<Vec<u8>, PluginFailure> {
        let teams = self
            .source
            .numbers_of(&request.org, &request.unit)
            .await
            .map_err(|_| PluginFailure::Failed)?;
        let answer = json!({
            "parts": parts(&teams, Language::English),
            "measures": measures(&teams),
            "translations": { "ja": parts(&teams, Language::Japanese) },
        });
        serde_json::to_vec(&answer).map_err(|_| PluginFailure::Failed)
    }
}

#[cfg(test)]
mod tests;
