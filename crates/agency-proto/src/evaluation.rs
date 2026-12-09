//! How fast a team's work ships, worked out by the team's node from its pull requests on GitHub and its
//! token usage (docs/protocol.md, "Evaluation"). Counts and seconds are integers; costs are estimates at
//! API prices in US dollars, as in `usage`. An optional field is left out, never null.
use crate::ids::Id;
use crate::participant_metrics::{MAX_NAME_BYTES, MAX_PARTICIPANTS};
use crate::timestamp::{Date, Timestamp};
use crate::usage::{valid_days, TokenCounts};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Merged pull requests by the Conventional Commits type of their titles. Anything that is not one of
/// the six types is `other`. A pull request that reverts another is counted in `reverts`, not here, so
/// the pull requests merged are these counts and `reverts` together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MergedCounts {
    pub feat: u32,
    pub fix: u32,
    pub refactor: u32,
    pub docs: u32,
    pub test: u32,
    pub chore: u32,
    pub other: u32,
}

impl MergedCounts {
    /// Adds `other`'s counts to these.
    pub fn add(&mut self, other: &MergedCounts) {
        self.feat += other.feat;
        self.fix += other.fix;
        self.refactor += other.refactor;
        self.docs += other.docs;
        self.test += other.test;
        self.chore += other.chore;
        self.other += other.other;
    }

    /// Every count together.
    pub fn total(&self) -> u32 {
        self.feat + self.fix + self.refactor + self.docs + self.test + self.chore + self.other
    }
}

/// The pull requests of one repository that merged in the period and count for no team, because the team
/// field of the board (docs/glossary.md, "Pull request without a team") has no option for them: the same
/// counts as a summary, and the reverts apart as there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WithoutTeamRepository {
    /// `owner/name`.
    pub repo: String,
    pub merged: MergedCounts,
    pub reverts: u32,
}

/// The org's pull requests without a team: each once, whatever number of its teams share the repository. The
/// totals are the sums of `byRepository`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OrgWithoutTeam {
    pub merged: MergedCounts,
    pub reverts: u32,
    /// By repository name, in order.
    pub by_repository: Vec<WithoutTeamRepository>,
}

/// One calendar day in the node's time zone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DayEvaluation {
    pub date: Date,
    pub merged: MergedCounts,
    /// Pull requests merged that day that revert another.
    pub reverts: u32,
    /// Seconds main's CI was red that day; a span across midnight is split between the days.
    #[ts(type = "number")]
    pub main_red_seconds: u64,
    /// Estimated cost of that day's tokens. Left out when the team's runtime reports no token usage: the cost
    /// is then not known, which is not a cost of 0 (a day of known usage with no cost says 0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cost_usd: Option<f64>,
    /// Pull request opened to merged, one for each pull request merged that day.
    #[ts(type = "Array<number>")]
    pub pr_lead_seconds: Vec<u64>,
    /// Issue started (its first move to In Progress on the board, else the pull request's first commit)
    /// to merged, one for each merged pull request that has an issue.
    #[ts(type = "Array<number>")]
    pub issue_lead_seconds: Vec<u64>,
}

/// The lead times of the period's new features alone: the pull requests whose work type is new feature
/// (the board's "Work type" of the issue they close, else the title's `feat`; a revert is none). It is the
/// number new-feature speed is read from, since the summary's lead times are over every pull request. A
/// median or p90 is left out when there are no samples, as in `EvaluationSummary`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct NewFeatureSummary {
    /// The new features merged in the period.
    pub merged: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number")]
    pub pr_lead_median_seconds: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number")]
    pub pr_lead_p90_seconds: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number")]
    pub issue_lead_median_seconds: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number")]
    pub issue_lead_p90_seconds: Option<u64>,
}

/// The numbers for the whole period, worked out by the node so that a screen and an agent that cites
/// them agree. A median or p90 is left out when there are no samples. The p90 is the nearest rank
/// (`sorted[ceil(0.9 n) - 1]`); the median of an even count is the mean of the two middle samples,
/// rounded down to a whole second.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct EvaluationSummary {
    pub merged: MergedCounts,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number")]
    pub pr_lead_median_seconds: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number")]
    pub pr_lead_p90_seconds: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number")]
    pub issue_lead_median_seconds: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(type = "number")]
    pub issue_lead_p90_seconds: Option<u64>,
    #[ts(type = "number")]
    pub main_red_seconds: u64,
    /// The longest single span main was red in the period.
    #[ts(type = "number")]
    pub longest_red_seconds: u64,
    pub reverts: u32,
    /// The period's cost divided by the pull requests merged in it (`merged` and `reverts`); the token
    /// usage is per day, so there is no per-pull-request attribution. Left out when nothing merged, and when
    /// the team's runtime reports no token usage (a cost that is not known is not 0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_per_merged_pr_usd: Option<f64>,
    /// The lead times of the new features alone; left out when none merged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_feature: Option<NewFeatureSummary>,
}

/// One participant's numbers over the period, added up from the team runtime's `participantMetrics` and
/// the pull requests GitHub says were merged (docs/protocol.md, "Participant metrics").
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct ParticipantEvaluation {
    /// The participant's name in the team runtime.
    pub name: String,
    /// Seconds in the period at least one of the participant's sessions was working, was waiting for
    /// a human's decision, or was alive and neither.
    #[ts(type = "number")]
    pub busy_seconds: u64,
    #[ts(type = "number")]
    pub waiting_seconds: u64,
    #[ts(type = "number")]
    pub idle_seconds: u64,
    /// Estimated cost of the participant's tokens, rounded to cents.
    pub cost_usd: f64,
    pub tokens: TokenCounts,
    /// The pull requests merged in the period (`merged` and `reverts` of the summary together) whose
    /// author the runtime named this participant.
    pub merged: u32,
    /// `costUsd` divided by `merged`; left out when the participant merged nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_per_merged_pr_usd: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TeamEvaluation {
    pub team: Id,
    /// The period's first and last calendar day in the time zone of the team's node, written like
    /// `byDay[].date`. Every day in `byDay` lies inside it, so a team is drawn against its own period.
    pub from: Date,
    pub until: Date,
    pub summary: EvaluationSummary,
    /// Oldest day first; days with nothing in them may be left out.
    pub by_day: Vec<DayEvaluation>,
    /// Whether the team's runtime reports token usage, so that its costs are costs. It is true for a team that spent
    /// nothing too, which has no day with a cost to say so; it is left out for a team whose usage is not known, and by
    /// a node of an earlier release, whose days then say it: a day with a cost.
    #[serde(
        rename = "usageKnown",
        default,
        skip_serializing_if = "std::ops::Not::not"
    )]
    #[ts(as = "Option<bool>", optional)]
    pub is_usage_known: bool,
    /// The team's participants, by name, when its runtime reports them: none otherwise (also from a node
    /// that does not know of them).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ParticipantEvaluation>>", optional)]
    pub participants: Vec<ParticipantEvaluation>,
    /// The pull requests merged in the period that no participant is named the author of. The merged pull
    /// requests of `participants` and these add up to the summary's `merged` and `reverts`. Left out when
    /// it is 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[ts(as = "Option<u32>", optional)]
    pub unattributed_merged: u32,
    /// The summary of each repository that had a merged pull request or a CI run in the period, by name; left
    /// out unless at least two had, since one would repeat the team's summary.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<RepositoryEvaluation>>", optional)]
    pub by_repository: Vec<RepositoryEvaluation>,
    /// When the node read GitHub for these numbers (the oldest read, when the team's repositories were read at
    /// different times). A node serves what it read within the day while it reads again, so the numbers are as
    /// old as this says; a screen shows how old. Left out when the node does not say. It is never after the
    /// answer's `generatedAt`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub read_at: Option<Timestamp>,
    /// For a team that shares its repositories with others (its `delivery` names the board's team field), the
    /// pull requests merged in the period that count for no team, by repository name, in order: they are in
    /// no team's `summary`. With a team's own `merged` and `reverts` they add up, for each type, to every pull
    /// request merged in those repositories. Left out when the team names no team field or none is without a
    /// team.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<WithoutTeamRepository>>", optional)]
    pub without_team: Vec<WithoutTeamRepository>,
}

fn is_zero(count: &u32) -> bool {
    *count == 0
}

/// One repository's numbers over the period: the summary of the pull requests merged into it and of the CI
/// runs on its default branch alone. The cost is the team's tokens by day, which no repository owns, so
/// `costPerMergedPrUsd` is always left out here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RepositoryEvaluation {
    /// `owner/name`.
    pub repo: String,
    pub summary: EvaluationSummary,
}

/// The most repositories a team's report breaks its numbers down by, and the longest repository name.
pub const MAX_REPOSITORIES: usize = 50;
pub const MAX_REPOSITORY_BYTES: usize = 140;

/// A team the node could not get numbers for. The reason is plain text with no secret and no address. `code` says it
/// as a code a client can put in its viewer's language (docs/protocol.md, "Reason codes"); it is left out where the
/// reason is not about another node, and by a node that gives none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TeamUnavailable {
    pub team: Id,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub code: Option<crate::reason::ReasonCode>,
}

impl TeamUnavailable {
    /// A team with no numbers, with the reason in this node's words and no code.
    pub fn new(team: Id, reason: impl Into<String>) -> Self {
        Self {
            team,
            reason: reason.into(),
            code: None,
        }
    }

    /// The same, with the reason as a code.
    #[must_use]
    pub fn with_code(mut self, code: Option<crate::reason::ReasonCode>) -> Self {
        self.code = code;
        self
    }
}

/// `GET /api/orgs/<org>/evaluation?days=<n>`: every team of the org. The federation route answers the
/// same type with one team in `teams` (or the team in `unavailable`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Evaluation {
    pub org: Id,
    pub days: u32,
    /// The period's first and last calendar day in the time zone of the node that answers, written like
    /// `byDay[].date`. A team on a node in another time zone has its own `from` and `until`.
    pub from: Date,
    pub until: Date,
    pub generated_at: Timestamp,
    pub teams: Vec<TeamEvaluation>,
    /// Teams that could not answer, so that one of them does not blank the others.
    pub unavailable: Vec<TeamUnavailable>,
    /// The org's pull requests without a team, each once: for every repository the teams' lists name, the list of
    /// the first team (in the order of `teams`, which is the definition's) that lists it. Left out when no team
    /// lists any, and in the answer of a team's own node, which is one team's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub without_team: Option<OrgWithoutTeam>,
}

fn valid_cost(cost: f64) -> bool {
    cost.is_finite() && cost >= 0.0
}

/// The median of the samples: the middle one, or for an even count the mean of the two middle ones,
/// rounded down to a whole second. `None` without samples.
pub fn median(samples: &[u64]) -> Option<u64> {
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let middle = sorted.len() / 2;
    match sorted.len() {
        0 => None,
        count if count % 2 == 1 => Some(sorted[middle]),
        _ => {
            let (low, high) = (sorted[middle - 1], sorted[middle]);
            Some(low / 2 + high / 2 + (low % 2 + high % 2) / 2)
        }
    }
}

/// The p90 by nearest rank: `sorted[ceil(0.9 n) - 1]`. `None` without samples.
pub fn p90(samples: &[u64]) -> Option<u64> {
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let rank = (9 * sorted.len()).div_ceil(10);
    rank.checked_sub(1).map(|index| sorted[index])
}

/// The number of calendar days from `from` to `until`, both included.
fn period_days(from: &Date, until: &Date) -> Option<i64> {
    let format = time::macros::format_description!("[year]-[month]-[day]");
    let day = |date: &Date| time::Date::parse(date.as_str(), &format).ok();
    Some(i64::from(day(until)?.to_julian_day() - day(from)?.to_julian_day()) + 1)
}

/// The days an answer says it covers: `from` is not after `until`, and the period is `days` long.
pub(crate) fn check_period(from: &Date, until: &Date, days: u32) -> Result<(), String> {
    if from.as_str() > until.as_str() {
        return Err("reported a period that ends before it starts".into());
    }
    if period_days(from, until) != Some(i64::from(days)) {
        return Err(format!("reported a period that is not {days} days long"));
    }
    Ok(())
}

/// What `Evaluation` and `Effort` have in common, for one check.
pub(crate) struct Answer<'a> {
    pub org: &'a Id,
    pub days: u32,
    pub from: &'a Date,
    pub until: &'a Date,
    pub teams: Vec<&'a Id>,
    pub unavailable: &'a [TeamUnavailable],
}

/// Checks that an answer is for the org and range that were asked for, covers a period of that many
/// days, and names no team twice.
pub(crate) fn check_answer(org: &Id, days: u32, answer: &Answer) -> Result<(), String> {
    if answer.org != org || answer.days != days || !valid_days(days) {
        return Err(format!(
            "reported {} over {} days instead of {org} over {days} days",
            answer.org, answer.days
        ));
    }
    check_period(answer.from, answer.until, days)?;
    let mut named = answer.teams.clone();
    named.extend(answer.unavailable.iter().map(|team| &team.team));
    let count = named.len();
    named.sort();
    named.dedup();
    if named.len() != count {
        return Err("reported a team twice".into());
    }
    Ok(())
}

/// Checks the days of one team's report: in order, inside the team's own period, at most `days` of them,
/// and every cost a number that is not negative.
pub(crate) fn check_days(
    dates: &[&Date],
    from: &Date,
    until: &Date,
    costs: &[f64],
    days: u32,
) -> Result<(), String> {
    check_period(from, until, days)?;
    if dates
        .windows(2)
        .any(|pair| pair[0].as_str() >= pair[1].as_str())
    {
        return Err("reported days out of order".into());
    }
    if dates
        .iter()
        .any(|date| date.as_str() < from.as_str() || date.as_str() > until.as_str())
    {
        return Err("reported a day outside the period".into());
    }
    if dates.len() > days as usize {
        return Err(format!("reported more than {days} days"));
    }
    if costs.iter().any(|cost| !valid_cost(*cost)) {
        return Err("reported a malformed cost".into());
    }
    Ok(())
}

/// The pull requests merged in the period, as the summary counts them.
fn merged_total(summary: &EvaluationSummary) -> u64 {
    let counts = summary.merged;
    [
        counts.feat,
        counts.fix,
        counts.refactor,
        counts.docs,
        counts.test,
        counts.chore,
        counts.other,
        summary.reverts,
    ]
    .iter()
    .map(|count| u64::from(*count))
    .sum()
}

/// Checks that the new features are no more than the pull requests the summary counts by type.
fn check_new_feature(summary: &EvaluationSummary) -> Result<(), String> {
    let Some(features) = &summary.new_feature else {
        return Ok(());
    };
    let counts = summary.merged;
    let typed: u64 = [
        counts.feat,
        counts.fix,
        counts.refactor,
        counts.docs,
        counts.test,
        counts.chore,
        counts.other,
    ]
    .iter()
    .map(|count| u64::from(*count))
    .sum();
    if features.merged == 0 {
        return Err("reported a new-feature part with no new feature".into());
    }
    if u64::from(features.merged) > typed {
        return Err("reported more new features than pull requests merged".into());
    }
    Ok(())
}

/// Checks a team's participants: each named and listed once, no more time than the period holds (the three
/// times of a participant add up to at most `days` times 86 400 seconds), costs that are numbers not
/// negative, and their merged pull requests, with the unattributed ones, adding up to the summary's.
fn check_participants(team: &TeamEvaluation, team_days: u32) -> Result<(), String> {
    if team.participants.is_empty() && team.unattributed_merged == 0 {
        return Ok(());
    }
    if team.participants.len() > MAX_PARTICIPANTS {
        return Err("reported more participants than a report may hold".into());
    }
    let mut names = std::collections::BTreeSet::new();
    let mut merged = u64::from(team.unattributed_merged);
    for participant in &team.participants {
        let name = &participant.name;
        if name.is_empty() || name.len() > MAX_NAME_BYTES || !names.insert(name.as_str()) {
            return Err("reported a participant without a usable name, or twice".into());
        }
        let seconds = [
            participant.busy_seconds,
            participant.waiting_seconds,
            participant.idle_seconds,
        ]
        .iter()
        .fold(0u64, |sum, part| sum.saturating_add(*part));
        if seconds > u64::from(team_days) * 86_400 {
            return Err(format!(
                "reported more time than the period holds for {name}"
            ));
        }
        let costs = [
            Some(participant.cost_usd),
            participant.cost_per_merged_pr_usd,
        ];
        if costs.iter().flatten().any(|cost| !valid_cost(*cost)) {
            return Err(format!("reported a malformed cost for {name}"));
        }
        merged += u64::from(participant.merged);
    }
    if merged != merged_total(&team.summary) {
        return Err("reported merged pull requests of participants that do not add up".into());
    }
    Ok(())
}

/// Whether `name` is a repository as GitHub writes it, `owner/name`: two parts of letters, digits, `.`, `_` and `-`,
/// neither empty nor `.` or `..` (a path step), at most `MAX_REPOSITORY_BYTES` in all. It is the one rule for every
/// repository name the node reads: from its configuration, from a report another node sends, and before a name goes
/// into a request path or a link.
pub fn is_repository(name: &str) -> bool {
    split_repository(name).is_some()
}

/// The owner and the name of a repository, when `name` is one (see `is_repository`).
pub fn split_repository(name: &str) -> Option<(&str, &str)> {
    if name.len() > MAX_REPOSITORY_BYTES {
        return None;
    }
    let (owner, repo) = name.split_once('/')?;
    (is_repository_part(owner) && is_repository_part(repo)).then_some((owner, repo))
}

/// Whether `part` can be an owner or a repository name on its own: letters, digits, `.`, `_` and `-`, not empty, and
/// not `.` or `..` (a path step). A bare repository name, with no owner, is one part.
pub fn is_repository_part(part: &str) -> bool {
    !part.is_empty()
        && !matches!(part, "." | "..")
        && part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Checks a team's repositories: named `owner/name`, in order and once, with no cost, and adding up to the
/// team's summary: the same pull requests by type and the same reverts, and a red time of the team that is
/// at least the longest of theirs and at most their sum (the branches can be red at the same time).
/// A team's token usage is known or it is not: every day has its `costUsd` or none does, and a cost per merged pull
/// request is only there when every day has one (a cost that is not known is not 0).
fn check_costs_known(team: &TeamEvaluation) -> Result<(), String> {
    let with_cost = team
        .by_day
        .iter()
        .filter(|day| day.cost_usd.is_some())
        .count();
    if with_cost != 0 && with_cost != team.by_day.len() {
        return Err("reported a cost for some days of a team and not for the others".into());
    }
    if team.is_usage_known && with_cost != team.by_day.len() {
        return Err("reported a team's usage as known and a day of it with no cost".into());
    }
    if team.summary.cost_per_merged_pr_usd.is_some() && with_cost != team.by_day.len() {
        return Err(
            "reported a cost per merged pull request for a team whose days have no cost".into(),
        );
    }
    Ok(())
}

fn check_by_repository(team: &TeamEvaluation) -> Result<(), String> {
    let found = &team.by_repository;
    if found.is_empty() {
        return Ok(());
    }
    if found.len() > MAX_REPOSITORIES {
        return Err("reported more repositories than a report may hold".into());
    }
    if found.iter().any(|one| !is_repository(&one.repo)) {
        return Err("reported a repository that is not written owner/name".into());
    }
    if found.windows(2).any(|pair| pair[0].repo >= pair[1].repo) {
        return Err("reported repositories out of order or twice".into());
    }
    if found
        .iter()
        .any(|one| one.summary.cost_per_merged_pr_usd.is_some())
    {
        return Err("reported a cost for a repository, which has none".into());
    }
    let sum = |count: fn(&EvaluationSummary) -> u32| -> u64 {
        found.iter().map(|one| u64::from(count(&one.summary))).sum()
    };
    let counts: [fn(&EvaluationSummary) -> u32; 8] = [
        |s| s.merged.feat,
        |s| s.merged.fix,
        |s| s.merged.refactor,
        |s| s.merged.docs,
        |s| s.merged.test,
        |s| s.merged.chore,
        |s| s.merged.other,
        |s| s.reverts,
    ];
    if counts
        .iter()
        .any(|count| sum(*count) != u64::from(count(&team.summary)))
    {
        return Err("reported repositories whose pull requests do not add up to the team's".into());
    }
    let red: Vec<u64> = found
        .iter()
        .map(|one| one.summary.main_red_seconds)
        .collect();
    let total = red.iter().fold(0u64, |sum, part| sum.saturating_add(*part));
    let longest = red.iter().copied().max().unwrap_or(0);
    if team.summary.main_red_seconds < longest || team.summary.main_red_seconds > total {
        return Err("reported repositories whose red time does not fit the team's".into());
    }
    Ok(())
}

/// A list of repositories' pull requests without a team is well formed: few, written owner/name, in order, none
/// twice, and none that has no pull request in it.
fn check_without_team_list(found: &[WithoutTeamRepository]) -> Result<(), String> {
    if found.len() > MAX_REPOSITORIES {
        return Err("reported more repositories without a team than a report may hold".into());
    }
    if found.iter().any(|one| !is_repository(&one.repo)) {
        return Err("reported a repository without a team that is not written owner/name".into());
    }
    // In order by name, and once: a repository's name ignores case, so `acme/App` and `acme/app` are one.
    if found
        .windows(2)
        .any(|pair| pair[0].repo.to_ascii_lowercase() >= pair[1].repo.to_ascii_lowercase())
    {
        return Err("reported repositories without a team out of order or twice".into());
    }
    if found
        .iter()
        .any(|one| one.merged.total() == 0 && one.reverts == 0)
    {
        return Err("reported a repository without a team that has none".into());
    }
    Ok(())
}

/// The org's part: well formed, its totals the sums of its repositories, and each repository the one of the
/// first team that lists it, with no repository of a team left out.
fn check_org_without_team(answer: &Evaluation) -> Result<(), String> {
    // A repository is named as its first team spells it, and two spellings that differ only in case are one
    // repository, which the teams read once.
    let mut expected: std::collections::BTreeMap<String, &WithoutTeamRepository> =
        std::collections::BTreeMap::new();
    for team in &answer.teams {
        for one in &team.without_team {
            expected.entry(one.repo.to_ascii_lowercase()).or_insert(one);
        }
    }
    let Some(org) = &answer.without_team else {
        return if expected.is_empty() {
            Ok(())
        } else {
            Err("left out the pull requests without a team that its teams report".into())
        };
    };
    check_without_team_list(&org.by_repository)?;
    if org.by_repository.iter().ne(expected.values().copied()) {
        return Err(
            "reported pull requests without a team that are not the first team's for each repository".into(),
        );
    }
    let mut merged = MergedCounts::default();
    let mut reverts = 0;
    for one in &org.by_repository {
        merged.add(&one.merged);
        reverts += one.reverts;
    }
    if merged != org.merged || reverts != org.reverts {
        return Err(
            "reported pull requests without a team that do not add up by repository".into(),
        );
    }
    Ok(())
}

impl Evaluation {
    /// Checks that this is a well-formed report of the org and range that were asked for.
    pub fn check(&self, org: &Id, days: u32) -> Result<(), String> {
        let answer = Answer {
            org: &self.org,
            days: self.days,
            from: &self.from,
            until: &self.until,
            teams: self.teams.iter().map(|team| &team.team).collect(),
            unavailable: &self.unavailable,
        };
        check_answer(org, days, &answer)?;
        for team in &self.teams {
            let dates: Vec<&Date> = team.by_day.iter().map(|day| &day.date).collect();
            let mut costs: Vec<f64> = team.by_day.iter().filter_map(|day| day.cost_usd).collect();
            costs.extend(team.summary.cost_per_merged_pr_usd);
            check_days(&dates, &team.from, &team.until, &costs, days)?;
            check_costs_known(team)?;
            check_new_feature(&team.summary)?;
            check_participants(team, days)?;
            check_by_repository(team)?;
            let made = crate::clock::parse(self.generated_at.as_str());
            let read = team
                .read_at
                .as_ref()
                .and_then(|at| crate::clock::parse(at.as_str()));
            if team.read_at.is_some() && (read.is_none() || made.is_none() || read > made) {
                return Err("reported numbers read after the answer was made".into());
            }
            check_without_team_list(&team.without_team)?;
        }
        check_org_without_team(self)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
