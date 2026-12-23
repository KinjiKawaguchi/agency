//! The plugin "delivery numbers" ("Delivery numbers" of "The plugins built into the node" in docs/protocol.md): the day
//! numbers of the team a unit itself holds, as outputs a KPI can take its numbers from. It is given those days by a
//! `DeliveryDaysSource` and nothing else of the node: it connects to no origin, holds no key and reads no file.
use super::delivery_words::{parts, unread_parts};
use super::development_words::Language;
use agency_core::connectors::value_of;
use agency_core::delivery::DayNumbers;
use agency_core::outcomes_config::Metric;
use agency_core::ports::{
    BuiltInKey, BuiltInPlugin, DeliveryDays, DeliveryDaysSource, NotRead, PluginFailure,
};
use agency_proto::explanation::Part;
use agency_proto::plugin::{Description, OutputSpec, PluginNumber, ReadRequest, PROTOCOL};
use agency_proto::target::TargetValue;
use agency_proto::Id;
use async_trait::async_trait;
use serde_json::json;
use std::sync::Arc;

pub const ID: &str = "agency-delivery";

/// The outputs, each the metric it gives, in the order the panel lists them.
pub(super) const OUTPUTS: [(&str, Metric); 5] = [
    ("new-features-merged", Metric::NewFeaturesMerged),
    (
        "new-feature-lead-seconds",
        Metric::NewFeaturePrLeadMedianSeconds,
    ),
    ("lead-seconds", Metric::PrLeadMedianSeconds),
    ("main-red-seconds", Metric::MainRedSeconds),
    ("cost-per-merged-pr", Metric::CostPerMergedPrUsd),
];

pub struct DeliveryNumbersPlugin {
    source: Arc<dyn DeliveryDaysSource>,
}

impl DeliveryNumbersPlugin {
    pub fn new(source: Arc<dyn DeliveryDaysSource>) -> Self {
        Self { source }
    }
}

fn id(raw: &str) -> Id {
    Id::parse(raw).expect("an id of this plugin is written as an id")
}

fn label_of(metric: Metric) -> &'static str {
    match metric {
        Metric::NewFeaturesMerged => "New features merged",
        Metric::NewFeaturePrLeadMedianSeconds => "Median lead time of new features",
        Metric::PrLeadMedianSeconds => "Median lead time of pull requests",
        Metric::MainRedSeconds => "Time main's CI was failing",
        Metric::CostPerMergedPrUsd => "Cost per merged pull request",
    }
}

/// The numbers of the days, one for each output and day that has one: a day without a median or a cost gives none.
fn numbers(days: &[DayNumbers]) -> Vec<PluginNumber> {
    days.iter()
        .flat_map(|day| {
            OUTPUTS.iter().filter_map(move |(output, metric)| {
                let value = value_of(*metric, day)?;
                Some(PluginNumber {
                    output: id(output),
                    date: day.date.clone(),
                    value: TargetValue::parse(&value.to_string()).ok()?,
                })
            })
        })
        .collect()
}

/// The answer's bytes: the panel in both languages and the numbers.
fn answer(
    numbers: Vec<PluginNumber>,
    panel: impl Fn(Language) -> Vec<Part>,
) -> Result<Vec<u8>, PluginFailure> {
    let answer = json!({
        "parts": panel(Language::English),
        "measures": [],
        "numbers": numbers,
        "translations": { "ja": panel(Language::Japanese) },
    });
    serde_json::to_vec(&answer).map_err(|_| PluginFailure::Failed)
}

#[async_trait]
impl BuiltInPlugin for DeliveryNumbersPlugin {
    fn id(&self) -> Id {
        id(ID)
    }

    fn label(&self) -> &str {
        "Delivery numbers"
    }

    fn reads(&self) -> &str {
        "The daily delivery numbers of the unit's own team over the last 30 finished days, from this node's own evaluation."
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
            outputs: OUTPUTS
                .iter()
                .map(|(output, metric)| OutputSpec {
                    id: id(output),
                    label: label_of(*metric).to_owned(),
                    unit: metric.unit(),
                })
                .collect(),
        }
    }

    async fn read(
        &self,
        request: &ReadRequest,
        _keys: &[BuiltInKey],
    ) -> Result<Vec<u8>, PluginFailure> {
        let read = self
            .source
            .days_of(&request.org, &request.unit)
            .await
            .map_err(|_| PluginFailure::Failed)?;
        match read {
            // A failed read is a failed call, so that the node says so and keeps what it read last.
            DeliveryDays::NotRead(NotRead::NotAvailable) => Err(PluginFailure::Failed),
            DeliveryDays::Read(days) => {
                let latest = days.last().ok_or(PluginFailure::Failed)?;
                answer(numbers(&days), |language| parts(latest, language))
            }
            unread => answer(vec![], |language| unread_parts(&unread, language)),
        }
    }
}

#[cfg(test)]
mod tests;
