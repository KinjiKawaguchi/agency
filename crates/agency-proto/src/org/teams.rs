//! A team's place in an org, and what the org intends for it.
use crate::ids::Id;
use crate::outcome::Aim;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A team and the node it runs on. Made with `TeamPlace::new`, so a new field gets its default in one place
/// and not in every place that builds one (other crates cannot build it by hand; a test keeps this crate
/// from doing it either).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
#[non_exhaustive]
pub struct TeamPlace {
    pub id: Id,
    pub label: String,
    pub department: Option<Id>,
    /// The node's origin (http or https, no path).
    pub node: String,
    /// What the org intends for the team. Absent when it states nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub plan: Option<TeamPlan>,
}

impl TeamPlace {
    /// A team in no department, with no plan, that runs at the node `node`.
    pub fn new(id: Id, label: impl Into<String>, node: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            department: None,
            node: node.into(),
            plan: None,
        }
    }

    /// The same team in this department (or in none).
    pub fn with_department(self, department: Option<Id>) -> Self {
        Self { department, ..self }
    }

    /// The same team with this label.
    pub fn with_label(self, label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ..self
        }
    }

    /// The same team on the node at this origin.
    pub fn with_node(self, node: impl Into<String>) -> Self {
        Self {
            node: node.into(),
            ..self
        }
    }

    /// The same team with this plan (or none).
    pub fn with_plan(self, plan: Option<TeamPlan>) -> Self {
        Self { plan, ..self }
    }
}

/// The most one team's weekly budget may be when a plan is written, in whole US dollars. Only a plan written now is
/// held to it (the root's node refuses to sign one above it): `validate` takes every version, old and new, and a
/// version already signed with more must stay valid for every node, so no bound is part of it. The org's cap
/// (`OrgBudget`) is a sum in 64 bits, which no number of teams at `u32::MAX` can overflow.
pub const MAX_WEEKLY_BUDGET_USD: u32 = 1_000_000;

/// What an org intends for a team: the share of its effort for each kind of work, and how much it
/// means to spend a week.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct TeamPlan {
    pub allocation: Allocation,
    /// The weekly spend the org intends, in whole US dollars, estimated at API prices like
    /// `TokenUsage.costUsd` (an integer, since the definition is signed as canonical JSON).
    pub weekly_budget_usd: u32,
    /// What the team's epics are meant to move: each epic paired with a KPI the org states. Left out when
    /// empty, so a plan signed before aims existed keeps its canonical JSON and signature.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Aim>>", optional)]
    pub aims: Vec<Aim>,
}

impl TeamPlan {
    /// A plan with no aims.
    pub fn new(allocation: Allocation, weekly_budget_usd: u32) -> Self {
        Self {
            allocation,
            weekly_budget_usd,
            aims: vec![],
        }
    }

    /// The same plan with these aims.
    pub fn with_aims(self, aims: Vec<Aim>) -> Self {
        Self { aims, ..self }
    }
}

/// Percent of a team's effort for each kind of work. The five add up to 100.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Allocation {
    pub new_feature: u32,
    pub improvement: u32,
    pub maintenance: u32,
    pub debt: u32,
    pub incident: u32,
}

impl Allocation {
    pub fn total(&self) -> u64 {
        [
            self.new_feature,
            self.improvement,
            self.maintenance,
            self.debt,
            self.incident,
        ]
        .into_iter()
        .map(u64::from)
        .sum()
    }
}
