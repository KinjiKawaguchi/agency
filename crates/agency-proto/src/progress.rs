//! How the org is doing, in one answer: what shipped, what the members put in, the ratios between them, and where the
//! funding stands (docs/protocol.md, "Progress"). It is worked out by the owner's node from the numbers it already
//! gives (`Evaluation`, from every node the org's teams run on, and `FundingOverview`), so that a screen and an agent
//! that cites them agree. Counts and seconds are integers; costs are estimates at API prices in US dollars. An
//! optional field is left out, never null.
use crate::budget::{BudgetState, OrgBudget};
use crate::effort::ByWorkType;
use crate::evaluation::{MergedCounts, TeamUnavailable};
use crate::funding_overview::FundingOverview;
use crate::ids::Id;
use crate::org::{Allocation, TeamPlan};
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
    /// The period's cost: the token costs of the teams whose cost is known (`byTeam[].costUsd`), added up. A team
    /// whose cost is not known is not in it: the figure is low by what it spent, and a reader says so. Left out
    /// when no team's cost is known, which is not a cost of 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    pub ratios: Ratios,
    /// The funding of every node the account works on, as `GET /api/funding` gives it.
    pub funding: FundingOverview,
    /// The thresholds of the sources of this node (`funding.nodes[0]`): the others' are theirs, and not told.
    pub thresholds: Vec<SourceThreshold>,
    /// Teams whose numbers could not be had, so that one of them does not blank the others.
    pub unavailable: Vec<TeamUnavailable>,
    /// What GitHub says of the repositories the node's `progress` setting names; left out when none is named.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github: Option<GithubProgress>,
    /// The period's cost by work type, the teams' `costByType` added up (those whose effort is known only); left out
    /// when no team's is. `unclassified` is what no work type was found for: work not merged yet, reverts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_by_type: Option<ByWorkType<f64>>,
    /// Teams whose effort (the split by work type) could not be had, with the reason, as `Effort` lists them. Such a
    /// team has no `costByType` or `share`: it is not zero.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<TeamUnavailable>>", optional)]
    pub effort_unavailable: Vec<TeamUnavailable>,
    /// The Monday-based week `weekSpendUsd` counts, in the node's time zone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub week_start: Option<Date>,
    /// The org's weekly budget against this week: the sum of the plans' budgets and the planned teams' spend, as
    /// `GET /api/orgs/<org>/teams/<team>/budget` gives it; left out when no team has a plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<OrgBudget>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DayProgress {
    pub date: Date,
    pub merged: MergedCounts,
    pub reverts: u32,
    /// What the teams whose cost is known spent that day, added up (a team with no entry that day spent nothing);
    /// left out exactly when the period's `costUsd` is, and not a cost of 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cost_usd: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct TeamProgress {
    pub team: Id,
    pub merged: MergedCounts,
    pub reverts: u32,
    /// The team's cost over the period (the sum of its days'); left out when it is not known: a team whose runtime
    /// reports no usage (it is in `effortUnavailable`) has a day's cost of 0 in `Evaluation`, which is not a cost of 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    /// When the node read GitHub for the team's numbers, as in `TeamEvaluation`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_at: Option<Timestamp>,
    /// What the org intends for the team (`teams[].plan` of the definition); left out when it states nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<TeamPlan>,
    /// The team's cost by work type over the period, as `Effort` gives it (an estimate, as the cost is); left out
    /// when the team's effort could not be had (see `effortUnavailable` of the org).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_by_type: Option<ByWorkType<f64>>,
    /// The measured split: `costByType` without `unclassified`, in whole percents that add up to 100, to set beside the
    /// plan's `allocation`. Left out when no cost was classified, so there is no split.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<Allocation>,
    /// What the team spent this week (from `weekStart` of the org); left out when its usage could not be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub week_spend_usd: Option<f64>,
    /// Where `weekSpendUsd` stands against the plan's weekly budget; left out without a plan or without a spend.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_state: Option<BudgetState>,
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

/// What GitHub says of the repositories of the review, over the same days: the issues closed, the requests of the
/// owner, the releases cut, and how far each node's release is behind the default branch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct GithubProgress {
    /// Issues (pull requests are not issues) closed in the period, in all the repositories read.
    pub issues_closed: u32,
    /// Of those, the ones that carry the label of the owner's requests.
    pub owner_requests_closed: u32,
    /// The owner's requests that are open now.
    pub owner_requests_open: u32,
    /// The oldest of the open ones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oldest_owner_request: Option<OpenRequestProgress>,
    /// Releases published in the period, oldest first.
    pub releases: Vec<ReleaseProgress>,
    /// The same by repository, in the order the repositories are named.
    pub by_repository: Vec<RepositoryProgress>,
    /// Each node's release against the default branch of the release repository; empty when the setting names none.
    pub nodes: Vec<NodeRelease>,
    /// Repositories that could not be read, so that one of them does not blank the others.
    pub unavailable: Vec<RepoUnavailable>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OpenRequestProgress {
    /// `owner/name`.
    pub repo: String,
    pub number: u64,
    pub opened_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReleaseProgress {
    pub repo: String,
    pub tag: String,
    pub published_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RepositoryProgress {
    pub repo: String,
    /// The pull requests merged into it in the period, by type (a revert is in `reverts`).
    pub merged: MergedCounts,
    pub reverts: u32,
    pub issues_closed: u32,
    pub owner_requests_closed: u32,
    pub owner_requests_open: u32,
    pub releases: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RepoUnavailable {
    pub repo: String,
    pub reason: String,
}

/// One node of the org and how far its release is behind. A node whose release is not known has `reason`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct NodeRelease {
    pub origin: String,
    pub label: String,
    /// The release the node says it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
    /// The commits the default branch has that the release's tag does not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behind_commits: Option<u32>,
    /// Of those, the ones whose message begins with `feat`; left out when GitHub did not list them all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behind_feat_commits: Option<u32>,
    /// Why there is no distance: no release known, or the tag could not be compared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}
