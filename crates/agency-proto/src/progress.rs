//! How the org is doing, in one answer: what shipped, what the members put in, the ratios between them, and where the
//! funding stands (docs/protocol.md, "Progress"). It is worked out by the owner's node from the numbers it already
//! gives (`Evaluation`, from every node the org's teams run on, and `FundingOverview`), so that a screen and an agent
//! that cites them agree. Counts and seconds are integers; costs are estimates at API prices in US dollars. An
//! optional field is left out, never null.
use crate::evaluation::{MergedCounts, TeamUnavailable};
use crate::funding_overview::FundingOverview;
use crate::ids::Id;
use crate::timestamp::{Date, Timestamp};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// `GET /api/orgs/<org>/progress?days=<n>`: the last `days` calendar days (default 7, 1 to 90), today included.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct OrgProgress {
    pub org: Id,
    pub days: u32,
    /// The first and last day of the period in the time zone of the node that answers.
    pub from: Date,
    pub until: Date,
    pub generated_at: Timestamp,
    /// What shipped: every team's pull requests, each once.
    pub merged: MergedCounts,
    /// Pull requests merged in the period that revert another; not in `merged`.
    pub reverts: u32,
    /// The same by day, oldest first. A team on a node in another time zone has its days of its own, so a day here
    /// adds up the teams' days of that date.
    pub by_day: Vec<DayProgress>,
    /// The same by team, in the order of the org's definition.
    pub by_team: Vec<TeamProgress>,
    /// What the members put in: each member of each team that reported any, by team and name.
    pub members: Vec<MemberProgress>,
    /// How many members had any busy time in the period.
    pub members_busy: u32,
    /// The period's cost: the teams' token costs added up.
    pub cost_usd: f64,
    pub ratios: Ratios,
    /// The funding of every node the account works on, as `GET /api/funding` gives it.
    pub funding: FundingOverview,
    /// The thresholds of the sources of this node (`funding.nodes[0]`): the others' are theirs, and not told.
    pub thresholds: Vec<SourceThreshold>,
    /// Teams whose numbers could not be had, so that one of them does not blank the others.
    pub unavailable: Vec<TeamUnavailable>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DayProgress {
    pub date: Date,
    pub merged: MergedCounts,
    pub reverts: u32,
    pub cost_usd: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct TeamProgress {
    pub team: Id,
    pub merged: MergedCounts,
    pub reverts: u32,
    pub cost_usd: f64,
    /// When the node read GitHub for the team's numbers, as in `TeamEvaluation`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_at: Option<Timestamp>,
}

/// One member's period, as in `ParticipantEvaluation`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemberProgress {
    pub team: Id,
    pub name: String,
    /// Seconds at least one of the member's sessions was working, was waiting for a human, or was alive and neither.
    #[ts(type = "number")]
    pub busy_seconds: u64,
    #[ts(type = "number")]
    pub waiting_seconds: u64,
    #[ts(type = "number")]
    pub idle_seconds: u64,
    pub cost_usd: f64,
    /// The pull requests merged in the period (reverts included) that the runtime names this member the author of.
    pub merged: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct Ratios {
    /// Busy time over busy and idle time of all members; waiting time for a human's decision is in neither. Left out
    /// when no member had either.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub utilization: Option<f64>,
    /// The period's whole cost over the new features merged (`merged.feat`): the cost of everything the org did, not
    /// only of features. Left out when none merged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_per_merged_feat_usd: Option<f64>,
    /// The period's whole cost over the pull requests merged (`merged` and `reverts`). Left out when none merged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_per_merged_pr_usd: Option<f64>,
}

/// The threshold of one source of this node, in percent of its 7-day window (as `agency funding list` gives it).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SourceThreshold {
    pub source: Id,
    pub seven_day_threshold: u32,
}
