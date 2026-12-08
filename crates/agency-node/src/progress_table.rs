//! The progress as a short table for a person: what `agency progress` prints and what the tool `org_progress` of
//! `agency mcp` says before its data.
use agency_proto::funding_overview::NodeFundingState;
use agency_proto::org::{printable, Allocation};
use agency_proto::progress::OrgProgress;
use std::fmt::Write;

fn hours(seconds: u64) -> String {
    format!("{:.1}h", seconds as f64 / 3600.0)
}

/// The period's cost, with what it leaves out: a team whose token usage is not known has no cost in it, so the
/// figure is low by what that team spent, and an org where no team knows its cost has none.
fn cost_text(progress: &OrgProgress) -> String {
    let unknown = progress
        .by_team
        .iter()
        .filter(|team| team.cost_usd.is_none())
        .count();
    match progress.cost_usd {
        None => "not known (no team reports token usage)".to_owned(),
        Some(cost) if unknown == 0 => format!("${cost:.2}"),
        Some(cost) => format!(
            "${cost:.2} ({unknown} of {} teams report no token usage; the figure leaves them out)",
            progress.by_team.len()
        ),
    }
}

/// The progress as a short table for a person.
pub fn render(progress: &OrgProgress) -> String {
    let mut out = String::new();
    let merged = &progress.merged;
    let _ = writeln!(
        out,
        "{} from {} to {} ({} days)",
        progress.org,
        progress.from.as_str(),
        progress.until.as_str(),
        progress.days
    );
    let _ = writeln!(
        out,
        "Merged: {} (feat {}, fix {}, refactor {}, docs {}, test {}, chore {}, other {}), reverts {}",
        merged.total(),
        merged.feat,
        merged.fix,
        merged.refactor,
        merged.docs,
        merged.test,
        merged.chore,
        merged.other,
        progress.reverts
    );
    let _ = writeln!(out, "Cost: {}", cost_text(progress));
    let ratio =
        |value: Option<f64>, text: fn(f64) -> String| value.map_or_else(|| "-".to_owned(), text);
    let _ = writeln!(
        out,
        "Utilization: {}  Cost per feat PR: {}  Cost per PR: {}  Members busy: {}",
        ratio(progress.ratios.utilization, |value| format!(
            "{:.1}%",
            value * 100.0
        )),
        ratio(progress.ratios.cost_per_merged_feat_usd, |value| format!(
            "${value:.2}"
        )),
        ratio(progress.ratios.cost_per_merged_pr_usd, |value| format!(
            "${value:.2}"
        )),
        progress.members_busy
    );
    let _ = writeln!(out, "\nDay         Merged  Reverts  Cost");
    for day in &progress.by_day {
        let _ = writeln!(
            out,
            "{}  {:>6}  {:>7}  {}",
            day.date.as_str(),
            day.merged.total(),
            day.reverts,
            day.cost_usd
                .map_or_else(|| "-".to_owned(), |cost| format!("${cost:.2}"))
        );
    }
    let _ = writeln!(
        out,
        "\nTeam / member        Busy    Waiting  Idle     Cost     Merged"
    );
    for member in &progress.members {
        let _ = writeln!(
            out,
            "{:<20} {:>7} {:>8} {:>8} {:>8} {:>6}",
            format!("{}/{}", member.team, printable(&member.name)),
            hours(member.busy_seconds),
            hours(member.waiting_seconds),
            hours(member.idle_seconds),
            format!("${:.2}", member.cost_usd),
            member.merged
        );
    }
    out.push_str(&plan_lines(progress));
    let _ = writeln!(out, "\nFunding");
    for entry in &progress.funding.nodes {
        match &entry.state {
            NodeFundingState::Read { sources } => {
                for source in sources {
                    let _ = writeln!(out, "{}", funding_line(progress, &entry.node.label, source));
                }
            }
            NodeFundingState::Unreachable { reason, .. } => {
                let _ = writeln!(
                    out,
                    "{}: not read ({})",
                    entry.node.label,
                    printable(reason)
                );
            }
            NodeFundingState::NotOffered { .. } | NodeFundingState::NotShown => {
                let _ = writeln!(out, "{}: not shown", entry.node.label);
            }
        }
    }
    if let Some(github) = &progress.github {
        out.push_str(&github_lines(github));
    }
    for gap in &progress.unavailable {
        let _ = writeln!(
            out,
            "\nNo numbers for team {}: {}",
            gap.team,
            printable(&gap.reason)
        );
    }
    out
}

fn funding_line(
    progress: &OrgProgress,
    node: &str,
    source: &agency_proto::funding_overview::FundingCard,
) -> String {
    use agency_proto::client::UsageWindowName::SevenDay;
    let window = source.windows.iter().find(|window| window.name == SevenDay);
    let threshold = progress
        .thresholds
        .iter()
        .find(|one| one.source == source.id)
        .map_or_else(String::new, |one| {
            format!(", threshold {}%", one.seven_day_threshold)
        });
    match window {
        Some(window) => format!(
            "{}/{}: {}% of 7 days{threshold}, resets {}",
            printable(node),
            printable(&source.label),
            window.utilization,
            window.resets_at
        ),
        None => format!(
            "{}/{}: usage unknown",
            printable(node),
            printable(&source.label)
        ),
    }
}

/// What GitHub adds: the issues, the owner's requests, the releases, and how far each node is behind.
fn percents(split: &Allocation) -> String {
    format!(
        "new feature {}%, improvement {}%, maintenance {}%, debt {}%, incident {}%",
        split.new_feature, split.improvement, split.maintenance, split.debt, split.incident
    )
}

/// Each team's measured split beside its plan, its cost by work type, and this week's spend against its budget. Empty
/// when the node told none of them (an older node, or no team with a plan, an effort or a spend).
fn plan_lines(progress: &OrgProgress) -> String {
    let mut out = String::new();
    let week = progress.week_start.as_ref().map_or(String::new(), |start| {
        format!(" (week from {})", start.as_str())
    });
    for team in &progress.by_team {
        let told =
            team.plan.is_some() || team.cost_by_type.is_some() || team.week_spend_usd.is_some();
        if !told {
            continue;
        }
        if out.is_empty() {
            let _ = writeln!(out, "\nPlan and effort{week}");
        }
        let _ = writeln!(out, "{}", team.team);
        if let Some(split) = &team.share {
            // The split is of the classified cost only: say how much of the cost is not in it.
            let left_out = team.cost_by_type.as_ref().map_or(String::new(), |costs| {
                let total = costs.new_feature
                    + costs.improvement
                    + costs.maintenance
                    + costs.debt
                    + costs.incident
                    + costs.unclassified;
                if total > 0.0 {
                    format!(
                        " (unclassified {:.0}% of the cost, not in these)",
                        costs.unclassified / total * 100.0
                    )
                } else {
                    String::new()
                }
            });
            let _ = writeln!(out, "  measured: {}{left_out}", percents(split));
        }
        if let Some(plan) = &team.plan {
            let _ = writeln!(out, "  plan:     {}", percents(&plan.allocation));
        }
        if let Some(costs) = &team.cost_by_type {
            let _ = writeln!(
                out,
                "  cost: new feature ${:.2}, improvement ${:.2}, maintenance ${:.2}, debt ${:.2}, incident ${:.2}, unclassified ${:.2}",
                costs.new_feature, costs.improvement, costs.maintenance, costs.debt, costs.incident, costs.unclassified
            );
        }
        match (team.week_spend_usd, &team.plan) {
            (Some(spent), Some(plan)) => {
                let state = team.budget_state.map_or(String::new(), |state| {
                    format!(" ({state:?})").to_lowercase()
                });
                let _ = writeln!(
                    out,
                    "  week: ${spent:.2} of ${}{state}",
                    plan.weekly_budget_usd
                );
            }
            (Some(spent), None) => {
                let _ = writeln!(out, "  week: ${spent:.2}");
            }
            (None, Some(plan)) => {
                let _ = writeln!(out, "  week: not read, of ${}", plan.weekly_budget_usd);
            }
            (None, None) => {}
        }
    }
    for gone in &progress.effort_unavailable {
        let _ = writeln!(
            out,
            "{}: effort not read ({})",
            gone.team,
            printable(&gone.reason)
        );
    }
    if let Some(budget) = &progress.budget {
        let partial = if budget.partial { ", not all read" } else { "" };
        let cap = budget
            .cap_usd
            .map_or_else(|| ", no cap".to_owned(), |cap| format!(" of ${cap}"));
        let _ = writeln!(
            out,
            "Org budget this week: ${:.2}{cap}{partial}",
            budget.spent_usd
        );
    }
    out
}

fn github_lines(github: &agency_proto::progress::GithubProgress) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "\nGitHub");
    let _ = writeln!(
        out,
        "Issues closed: {} (owner requests closed {}, open {})",
        github.issues_closed, github.owner_requests_closed, github.owner_requests_open
    );
    if let Some(oldest) = &github.oldest_owner_request {
        let _ = writeln!(
            out,
            "Oldest open owner request: {}#{} since {}",
            printable(&oldest.repo),
            oldest.number,
            oldest.opened_at
        );
    }
    for repo in &github.by_repository {
        let _ = writeln!(
            out,
            "{}: merged {} (feat {}), issues closed {}, releases {}",
            printable(&repo.repo),
            repo.merged.total() + repo.reverts,
            repo.merged.feat,
            repo.issues_closed,
            repo.releases
        );
    }
    for release in &github.releases {
        let _ = writeln!(
            out,
            "Release {} of {} at {}",
            printable(&release.tag),
            printable(&release.repo),
            release.published_at
        );
    }
    for node in &github.nodes {
        let release = node
            .release
            .as_deref()
            .map_or("unknown".to_owned(), printable);
        let behind = match (node.behind_commits, node.behind_feat_commits, &node.reason) {
            (Some(commits), Some(feat), _) => {
                format!("{commits} commits behind main ({feat} feat)")
            }
            (Some(commits), None, _) => format!("{commits} commits behind main"),
            (None, _, Some(reason)) => format!("not compared ({})", printable(reason)),
            (None, _, None) => "not compared".to_owned(),
        };
        let _ = writeln!(
            out,
            "Node {} runs {release}: {behind}",
            printable(&node.label)
        );
    }
    for gap in &github.unavailable {
        let _ = writeln!(
            out,
            "{}: not read ({})",
            printable(&gap.repo),
            printable(&gap.reason)
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::progress::GithubProgress;
    use serde_json::json;

    fn github() -> GithubProgress {
        serde_json::from_value(json!({
            "issuesClosed": 9, "ownerRequestsClosed": 3, "ownerRequestsOpen": 2,
            "oldestOwnerRequest": {"repo": "acme/app", "number": 30, "openedAt": "2026-11-10T08:00:00Z"},
            "releases": [{"repo": "acme/app", "tag": "v0.7.0", "publishedAt": "2026-11-23T08:00:00Z"}],
            "byRepository": [{"repo": "acme/app", "merged": {"feat": 3, "fix": 1, "refactor": 0, "docs": 0, "test": 0, "chore": 0, "other": 0},
                              "reverts": 1, "issuesClosed": 9, "ownerRequestsClosed": 3, "ownerRequestsOpen": 2, "releases": 1}],
            "nodes": [
                {"origin": "https://alice.example", "label": "alice", "release": "0.7.0", "behindCommits": 12, "behindFeatCommits": 4},
                {"origin": "https://lab.example", "label": "lab", "release": "0.6.0", "behindCommits": 300},
                {"origin": "https://far.example", "label": "far", "reason": "this node has not read what the node runs"}
            ],
            "unavailable": [{"repo": "acme/gone", "reason": "GitHub did not answer the request"}]
        }))
        .unwrap()
    }

    #[test]
    fn says_the_issues_the_requests_the_releases_and_how_far_each_node_is_behind() {
        let said = github_lines(&github());
        for line in [
            "Issues closed: 9 (owner requests closed 3, open 2)",
            "Oldest open owner request: acme/app#30 since 2026-11-10T08:00:00Z",
            "acme/app: merged 5 (feat 3), issues closed 9, releases 1",
            "Release v0.7.0 of acme/app at 2026-11-23T08:00:00Z",
            "Node alice runs 0.7.0: 12 commits behind main (4 feat)",
            "Node lab runs 0.6.0: 300 commits behind main",
            "Node far runs unknown: not compared (this node has not read what the node runs)",
            "acme/gone: not read (GitHub did not answer the request)",
        ] {
            assert!(said.contains(line), "{line}\n{said}");
        }
    }

    #[test]
    fn the_plan_part_puts_the_measured_split_beside_the_plan_and_the_week_against_the_budget() {
        let sample = include_str!("../../../testdata/progress.sample.json");
        let mut progress: OrgProgress = serde_json::from_str(sample).unwrap();
        let mut older = progress.clone();
        older.by_team.iter_mut().for_each(|team| {
            team.plan = None;
            team.cost_by_type = None;
            team.share = None;
            team.week_spend_usd = None;
            team.budget_state = None;
        });
        older.effort_unavailable.clear();
        older.budget = None;
        assert!(
            !render(&older).contains("Plan and effort"),
            "an older node tells none"
        );
        assert!(
            render(&progress).contains("Plan and effort"),
            "the sample tells them"
        );
        let team: agency_proto::progress::TeamProgress = serde_json::from_value(json!({
            "team": "app", "merged": {"feat": 1, "fix": 0, "refactor": 0, "docs": 0, "test": 0, "chore": 0, "other": 0},
            "reverts": 0, "costUsd": 13.3,
            "plan": {"allocation": {"newFeature": 60, "improvement": 10, "maintenance": 15, "debt": 10, "incident": 5}, "weeklyBudgetUsd": 15},
            "costByType": {"newFeature": 3.75, "improvement": 0.0, "maintenance": 9.55, "debt": 0.0, "incident": 0.0, "unclassified": 0.0},
            "share": {"newFeature": 28, "improvement": 0, "maintenance": 72, "debt": 0, "incident": 0},
            "weekSpendUsd": 13.3, "budgetState": "warning"
        }))
        .unwrap();
        progress.by_team = vec![team];
        progress.week_start = Some(agency_proto::Date::parse("2026-11-23").unwrap());
        progress.effort_unavailable = vec![agency_proto::evaluation::TeamUnavailable {
            team: agency_proto::Id::parse("far").unwrap(),
            reason: "its node does not serve effort".into(),
        }];
        let said = render(&progress);
        for line in [
            "Plan and effort (week from 2026-11-23)",
            "  measured: new feature 28%, improvement 0%, maintenance 72%, debt 0%, incident 0% (unclassified 0% of the cost, not in these)",
            "Org budget this week:",
            "  plan:     new feature 60%, improvement 10%, maintenance 15%, debt 10%, incident 5%",
            "new feature $3.75, improvement $0.00, maintenance $9.55",
            "  week: $13.30 of $15 (warning)",
            "far: effort not read (its node does not serve effort)",
        ] {
            assert!(said.contains(line), "{line}\n{said}");
        }
    }

    #[test]
    fn the_table_names_the_share_of_the_cost_that_is_not_in_the_split_and_an_unknown_cap() {
        let sample = include_str!("../../../testdata/progress.sample.json");
        let mut progress: OrgProgress = serde_json::from_str(sample).unwrap();
        progress.by_team[0]
            .cost_by_type
            .as_mut()
            .unwrap()
            .unclassified = 13.3;
        let budget = progress.budget.as_mut().unwrap();
        budget.cap_usd = None;
        budget.partial = true;
        let said = render(&progress);
        assert!(
            said.contains("(unclassified 50% of the cost, not in these)"),
            "{said}"
        );
        assert!(
            said.contains("Org budget this week: $13.30, no cap, not all read"),
            "{said}"
        );
        assert!(!said.contains("of $0"), "{said}");
    }

    #[test]
    fn a_table_without_github_has_no_github_part() {
        let sample = include_str!("../../../testdata/progress.sample.json");
        let mut progress: OrgProgress = serde_json::from_str(sample).unwrap();
        assert!(!render(&progress).contains("GitHub\n"));
        progress.github = Some(github());
        assert!(render(&progress).contains("\nGitHub\n"));
    }
}

#[cfg(test)]
mod cost_tests {
    use super::*;
    use agency_proto::progress::{DayProgress, TeamProgress};

    fn progress(cost: Option<f64>, team_costs: &[Option<f64>]) -> OrgProgress {
        let mut progress: OrgProgress = serde_json::from_value(serde_json::json!({
            "org": "acme", "days": 7, "from": "2026-11-18", "until": "2026-11-24",
            "generatedAt": "2026-11-24T12:00:00Z", "merged": {"feat": 0, "fix": 0, "refactor": 0, "docs": 0, "test": 0, "chore": 0, "other": 0}, "reverts": 0, "byDay": [], "byTeam": [],
            "members": [], "membersBusy": 0, "ratios": {}, "funding": {"nodes": []}, "thresholds": [],
            "unavailable": []
        }))
        .unwrap();
        progress.cost_usd = cost;
        progress.by_team = team_costs
            .iter()
            .enumerate()
            .map(|(index, team_cost)| {
                let mut team: TeamProgress = serde_json::from_value(serde_json::json!({
                    "team": format!("t{index}"), "merged": {"feat": 0, "fix": 0, "refactor": 0, "docs": 0, "test": 0, "chore": 0, "other": 0}, "reverts": 0
                }))
                .unwrap();
                team.cost_usd = *team_cost;
                team
            })
            .collect();
        progress
    }

    #[test]
    fn a_cost_that_is_not_known_is_not_told_as_0_and_what_it_leaves_out_is_named() {
        assert_eq!(
            cost_text(&progress(None, &[None, None])),
            "not known (no team reports token usage)"
        );
        assert_eq!(
            cost_text(&progress(Some(0.0), &[Some(0.0)])),
            "$0.00",
            "a known cost of 0 is 0"
        );
        assert_eq!(
            cost_text(&progress(Some(12.5), &[Some(12.5), None, None])),
            "$12.50 (2 of 3 teams report no token usage; the figure leaves them out)"
        );
    }

    #[test]
    fn a_day_with_no_cost_has_a_dash_and_not_a_cost_of_0() {
        let mut one = progress(None, &[None]);
        let date = serde_json::from_value(serde_json::json!("2026-11-24")).unwrap();
        one.by_day = vec![DayProgress {
            date,
            merged: Default::default(),
            reverts: 0,
            cost_usd: None,
        }];
        let table = render(&one);
        assert!(
            table.contains("2026-11-24       0        0  -\n"),
            "{table}"
        );
        assert!(table.contains("Cost: not known"), "{table}");
    }
}
