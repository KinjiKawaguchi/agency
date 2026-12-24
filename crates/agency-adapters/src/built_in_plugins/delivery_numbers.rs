//! The plugin "delivery numbers" ("Delivery numbers" of "The plugins built into the node" in docs/protocol.md): the day
//! numbers and the open issues of the team a unit itself holds, as outputs a KPI can take its numbers from. It is
//! given those by a `DeliveryDaysSource` and nothing else of the node: it connects to no origin, holds no key and
//! reads no file.
use super::delivery_words::{parts, unread_parts, wait_part};
use super::development_words::Language;
use agency_core::connectors::value_of;
use agency_core::delivery::DayNumbers;
use agency_core::outcomes_config::Metric;
use agency_core::ports::{
    BuiltInKey, BuiltInPlugin, DayWait, DeliveryDays, DeliveryDaysSource, Issues, NotRead,
    OpenIssues, PluginFailure, TeamDays,
};
use agency_proto::explanation::Part;
use agency_proto::outcome::KpiUnit;
use agency_proto::plugin::{Description, OutputSpec, PluginNumber, ReadRequest, PROTOCOL};
use agency_proto::target::TargetValue;
use agency_proto::{Date, Id};
use async_trait::async_trait;
use serde_json::json;
use std::sync::Arc;

pub const ID: &str = "agency-delivery";

/// The output of the wait for a decision, a number for each finished day that has one.
const WAIT: &str = "decision-wait-seconds";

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

/// Which of the open issues an output counts.
#[derive(Clone, Copy)]
pub(super) enum IssueCount {
    All,
    /// Those open longer than 14 days.
    Old,
}

/// The outputs of the open issues, which are counted at each read.
pub(super) const ISSUE_OUTPUTS: [(&str, IssueCount); 2] = [
    ("open-issues", IssueCount::All),
    ("open-issues-over-14-days", IssueCount::Old),
];

impl IssueCount {
    pub(super) fn of(self, issues: OpenIssues) -> u32 {
        match self {
            Self::All => issues.open,
            Self::Old => issues.older,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::All => "Open issues",
            Self::Old => "Issues open longer than 14 days",
        }
    }
}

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

/// The open issues as today's numbers, when they were counted. The node enters a day's last once the day is over.
fn issue_numbers(issues: Issues, today: &Date) -> Vec<PluginNumber> {
    let Issues::Counted(issues) = issues else {
        return vec![];
    };
    ISSUE_OUTPUTS
        .iter()
        .filter_map(|(output, count)| {
            Some(PluginNumber {
                output: id(output),
                date: today.clone(),
                value: TargetValue::parse(&count.of(issues).to_string()).ok()?,
            })
        })
        .collect()
}

/// The outputs of the open issues when they could not be counted this time.
fn unread_issues(issues: Issues) -> Vec<Id> {
    match issues {
        Issues::NotRead => ISSUE_OUTPUTS.iter().map(|(output, _)| id(output)).collect(),
        Issues::Counted(_) | Issues::Shared => vec![],
    }
}

/// The median wait of each day that has one.
fn wait_numbers(waits: &[DayWait]) -> Vec<PluginNumber> {
    waits
        .iter()
        .filter_map(|day| {
            Some(PluginNumber {
                output: id(WAIT),
                date: day.date.clone(),
                value: TargetValue::parse(&day.wait.median_seconds.to_string()).ok()?,
            })
        })
        .collect()
}

/// The outputs a KPI can be linked to: the metrics of a day, then the open issues and the wait for a decision.
fn outputs() -> Vec<OutputSpec> {
    let spec = |output: &str, label: &str, unit: KpiUnit| OutputSpec {
        id: id(output),
        label: label.to_owned(),
        unit,
    };
    let days = OUTPUTS
        .iter()
        .map(|(output, metric)| spec(output, label_of(*metric), metric.unit()));
    let issues = ISSUE_OUTPUTS
        .iter()
        .map(|(output, count)| spec(output, count.label(), KpiUnit::Count));
    let wait = spec(WAIT, "Median wait for a decision", KpiUnit::Seconds);
    days.chain(issues).chain([wait]).collect()
}

/// The outputs of the open issues when the team's repositories are shared, so that none can be told as its own.
fn shared_issues(issues: Issues) -> Vec<Id> {
    match issues {
        Issues::Shared => ISSUE_OUTPUTS.iter().map(|(output, _)| id(output)).collect(),
        Issues::Counted(_) | Issues::NotRead => vec![],
    }
}

/// The answer for a team that was read: the last finished day, the open issues and the last day's wait, and every
/// number.
fn team_answer(read: &TeamDays, waits: &[DayWait]) -> Result<Vec<u8>, PluginFailure> {
    let latest = read.days.last().ok_or(PluginFailure::Failed)?;
    let given = numbers(&read.days)
        .into_iter()
        .chain(issue_numbers(read.issues, &read.today))
        .chain(wait_numbers(waits))
        .collect();
    let gaps = Gaps {
        unread: unread_issues(read.issues),
        shared_repository: shared_issues(read.issues),
        ..Gaps::default()
    };
    answer(given, gaps, |language| {
        let mut shown = parts(latest, read.issues, language);
        shown.push(wait_part(waits.last(), language));
        shown
    })
}

/// The answer for a team without a repository: it has no delivery numbers, and its waits all the same.
fn no_repository_answer(read: &DeliveryDays, waits: &[DayWait]) -> Result<Vec<u8>, PluginFailure> {
    let gaps = Gaps {
        no_team_or_repository: repository_outputs(),
        ..Gaps::default()
    };
    answer(wait_numbers(waits), gaps, |language| {
        let mut shown = unread_parts(read, language);
        shown.push(wait_part(waits.last(), language));
        shown
    })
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

/// The outputs an answer has no number of, by why.
#[derive(Default)]
struct Gaps {
    unread: Vec<Id>,
    no_team_or_repository: Vec<Id>,
    counted_elsewhere: Vec<Id>,
    shared_repository: Vec<Id>,
}

/// The outputs that need a repository: all but the wait for a decision.
fn repository_outputs() -> Vec<Id> {
    let all = every_output().into_iter();
    all.filter(|output| output.as_str() != WAIT).collect()
}

fn every_output() -> Vec<Id> {
    outputs().into_iter().map(|one| one.id).collect()
}

/// The answer's bytes: the panel in both languages and the numbers.
fn answer(
    numbers: Vec<PluginNumber>,
    gaps: Gaps,
    panel: impl Fn(Language) -> Vec<Part>,
) -> Result<Vec<u8>, PluginFailure> {
    let answer = json!({
        "parts": panel(Language::English),
        "measures": [],
        "numbers": numbers,
        "unread": gaps.unread,
        "noTeamOrRepository": gaps.no_team_or_repository,
        "countedElsewhere": gaps.counted_elsewhere,
        "sharedRepository": gaps.shared_repository,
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
        "The daily delivery numbers of the unit's own team over the last 30 finished days, from this node's own evaluation, the open issues of its repositories, and how long its requests waited for a decision, from this node's record of the decisions applied to it."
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
            outputs: outputs(),
        }
    }

    async fn read(
        &self,
        request: &ReadRequest,
        _keys: &[BuiltInKey],
    ) -> Result<Vec<u8>, PluginFailure> {
        let (org, unit) = (&request.org, &request.unit);
        let unknown = |_| PluginFailure::Failed;
        let read = self.source.days_of(org, unit).await.map_err(unknown)?;
        let waits = self.source.waits_of(org, unit).await.map_err(unknown)?;
        match read {
            // A failed read is a failed call, so that the node says so and keeps what it read last.
            DeliveryDays::NotRead(NotRead::NotAvailable) => Err(PluginFailure::Failed),
            DeliveryDays::Read(team) => team_answer(&team, &waits),
            read @ DeliveryDays::NotRead(NotRead::NoRepositories) => {
                no_repository_answer(&read, &waits)
            }
            DeliveryDays::NoTeam => {
                let gaps = Gaps {
                    no_team_or_repository: every_output(),
                    ..Gaps::default()
                };
                answer(vec![], gaps, |language| {
                    unread_parts(&DeliveryDays::NoTeam, language)
                })
            }
            DeliveryDays::OnAnotherNode => {
                let gaps = Gaps {
                    counted_elsewhere: every_output(),
                    ..Gaps::default()
                };
                answer(vec![], gaps, |language| {
                    unread_parts(&DeliveryDays::OnAnotherNode, language)
                })
            }
        }
    }
}

#[cfg(test)]
mod tests;
