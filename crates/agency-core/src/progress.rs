//! How the org is doing in one read (docs/protocol.md, "Progress"): what `Evaluation` says of every team on every
//! node, added up, with the members' time, the ratios between them, and the funding of every node. It adds nothing
//! of its own to what those say: a number here is the sum or the quotient of numbers a screen can also read.
use crate::delivery::Period;
use crate::error::Result;
use crate::evaluation::org_evaluation;
use crate::funding_overview::funding_overview;
use crate::node::Node;
use crate::progress_github::github_progress;
use agency_proto::evaluation::{Evaluation, MergedCounts, TeamEvaluation};
use agency_proto::funding_overview::FundingOverview;
use agency_proto::progress::{
    DayProgress, MemberProgress, OrgProgress, Ratios, SourceThreshold, TeamProgress,
};
use agency_proto::Id;
use std::collections::BTreeMap;

/// How many days a progress read covers unless it says: the review the owner asks for is a week's.
pub const DEFAULT_DAYS: u32 = 7;

/// The progress of `org` over the last `days` days (default 7, at most 90), for its owner.
pub async fn org_progress(node: &Node, org: &Id, days: Option<u32>) -> Result<OrgProgress> {
    let days = crate::usage::check_days(days.unwrap_or(DEFAULT_DAYS))?;
    let period = Period::new(node.now(), node.utc_offset(), days);
    // Together: each waits on a different thing (the teams' nodes, the nodes' funding, GitHub), so that the review takes
    // as long as the slowest and not the sum, and none of them blocks it for longer than it is allowed to wait.
    let (evaluation, funding, github) = futures_util::future::join3(
        org_evaluation(node, org, Some(days)),
        funding_overview(node),
        github_progress(node, org, &period),
    )
    .await;
    let evaluation = evaluation?;
    let funding = funding?;
    let config = node.config();
    let entry = crate::own_node::load_own_entry(&config, node.store())?;
    let thresholds = crate::own_node::funding_sources(&config, entry.as_ref())
        .iter()
        .filter(|source| source.collector.is_some())
        .map(|source| SourceThreshold {
            source: source.id.clone(),
            seven_day_threshold: source
                .seven_day_threshold
                .unwrap_or(crate::funding_pick::DEFAULT_THRESHOLD),
        })
        .collect();
    let mut progress = progress_of(&evaluation, funding, thresholds);
    progress.github = github;
    Ok(progress)
}

/// Cents, as a cost is told everywhere else.
pub(crate) fn cents(cost: f64) -> f64 {
    (cost * 100.0).round() / 100.0
}

/// `part` over `whole`, left out when there is no whole.
pub(crate) fn quotient(part: f64, whole: f64) -> Option<f64> {
    (whole > 0.0).then_some(part / whole)
}

/// A ratio to three places, as a screen shows it.
fn thousandths(ratio: f64) -> f64 {
    (ratio * 1000.0).round() / 1000.0
}

/// A team's cost over the period, when its token usage is known: the team says so (also when it spent nothing, with no
/// day to carry a cost), or a day of it has a cost (a node of an earlier release does not say).
fn team_cost_of(team: &TeamEvaluation) -> Option<f64> {
    let is_known = team.is_usage_known || team.by_day.iter().any(|day| day.cost_usd.is_some());
    is_known.then(|| team.by_day.iter().filter_map(|day| day.cost_usd).sum())
}

/// The progress an evaluation, the funding and the thresholds add up to.
pub fn progress_of(
    evaluation: &Evaluation,
    funding: FundingOverview,
    thresholds: Vec<SourceThreshold>,
) -> OrgProgress {
    let mut merged = MergedCounts::default();
    let mut reverts = 0;
    // The cost and its ratios add up the teams whose token usage is known: a team whose runtime reports none has no
    // cost, and its pull requests are not shared a cost they do not have. With no such team there is no cost at all.
    let (mut cost, mut costed) = (0.0, MergedCounts::default());
    let mut is_any_cost_known = false;
    let mut costed_reverts = 0;
    let mut days: BTreeMap<String, DayProgress> = BTreeMap::new();
    let mut by_team = vec![];
    let mut members = vec![];
    for team in &evaluation.teams {
        let team_cost = team_cost_of(team);
        for day in &team.by_day {
            let one = days
                .entry(day.date.as_str().to_owned())
                .or_insert_with(|| DayProgress {
                    date: day.date.clone(),
                    merged: MergedCounts::default(),
                    reverts: 0,
                    cost_usd: None,
                });
            one.merged.add(&day.merged);
            one.reverts += day.reverts;
            if let Some(known) = day.cost_usd {
                one.cost_usd = Some(one.cost_usd.unwrap_or_default() + known);
            }
        }
        merged.add(&team.summary.merged);
        reverts += team.summary.reverts;
        if let Some(known) = team_cost {
            is_any_cost_known = true;
            cost += known;
            costed.add(&team.summary.merged);
            costed_reverts += team.summary.reverts;
        }
        by_team.push(TeamProgress {
            team: team.team.clone(),
            merged: team.summary.merged,
            reverts: team.summary.reverts,
            cost_usd: team_cost.map(cents),
            read_at: team.read_at.clone(),
            plan: None,
            cost_by_type: None,
            share: None,
            week_spend_usd: None,
            budget_state: None,
        });
        members.extend(team.participants.iter().map(|one| MemberProgress {
            team: team.team.clone(),
            name: one.name.clone(),
            busy_seconds: one.busy_seconds,
            waiting_seconds: one.waiting_seconds,
            idle_seconds: one.idle_seconds,
            cost_usd: one.cost_usd,
            merged: one.merged,
        }));
    }
    let busy: u64 = members.iter().map(|one| one.busy_seconds).sum();
    let idle: u64 = members.iter().map(|one| one.idle_seconds).sum();
    let prs = f64::from(costed.total() + costed_reverts);
    let ratios = Ratios {
        utilization: quotient(busy as f64, (busy + idle) as f64).map(thousandths),
        cost_per_merged_feat_usd: quotient(cost, f64::from(costed.feat)).map(cents),
        cost_per_merged_pr_usd: quotient(cost, prs).map(cents),
    };
    OrgProgress {
        org: evaluation.org.clone(),
        days: evaluation.days,
        from: evaluation.from.clone(),
        until: evaluation.until.clone(),
        generated_at: evaluation.generated_at.clone(),
        merged,
        reverts,
        by_day: days
            .into_values()
            .map(|one| DayProgress {
                cost_usd: is_any_cost_known.then(|| cents(one.cost_usd.unwrap_or_default())),
                ..one
            })
            .collect(),
        by_team,
        members_busy: members.iter().filter(|one| one.busy_seconds > 0).count() as u32,
        members,
        cost_usd: is_any_cost_known.then(|| cents(cost)),
        ratios,
        funding,
        thresholds,
        unavailable: evaluation.unavailable.clone(),
        github: None,
        cost_by_type: None,
        effort_unavailable: vec![],
        week_start: None,
        budget: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn counts(feat: u32, fix: u32) -> serde_json::Value {
        json!({"feat": feat, "fix": fix, "refactor": 0, "docs": 0, "test": 0, "chore": 0, "other": 0})
    }

    fn day(date: &str, feat: u32, fix: u32, reverts: u32, cost: f64) -> serde_json::Value {
        json!({"date": date, "merged": counts(feat, fix), "reverts": reverts, "mainRedSeconds": 0,
               "costUsd": cost, "prLeadSeconds": [], "issueLeadSeconds": []})
    }

    fn member(name: &str, busy: u64, waiting: u64, idle: u64, merged: u32) -> serde_json::Value {
        json!({"name": name, "busySeconds": busy, "waitingSeconds": waiting, "idleSeconds": idle,
               "costUsd": 1.5, "tokens": {"input": 0, "output": 0, "cacheRead": 0, "cacheWrite": 0},
               "merged": merged})
    }

    fn team(
        name: &str,
        feat: u32,
        fix: u32,
        reverts: u32,
        days: Vec<serde_json::Value>,
        members: Vec<serde_json::Value>,
    ) -> serde_json::Value {
        json!({"team": name, "from": "2026-11-23", "until": "2026-11-24",
               "summary": {"merged": counts(feat, fix), "mainRedSeconds": 0, "longestRedSeconds": 0, "reverts": reverts},
               "byDay": days, "participants": members, "readAt": "2026-11-24T11:50:00Z"})
    }

    fn evaluation(teams: Vec<serde_json::Value>) -> Evaluation {
        serde_json::from_value(json!({
            "org": "acme", "days": 2, "from": "2026-11-23", "until": "2026-11-24",
            "generatedAt": "2026-11-24T12:00:00Z", "teams": teams,
            "unavailable": [{"team": "far", "reason": "its node did not answer"}]
        }))
        .unwrap()
    }

    fn nobody() -> FundingOverview {
        FundingOverview { nodes: vec![] }
    }

    fn two_teams() -> OrgProgress {
        let app = team(
            "app",
            3,
            1,
            1,
            vec![
                day("2026-11-23", 2, 1, 0, 9.555),
                day("2026-11-24", 1, 0, 1, 3.75),
            ],
            vec![member("a", 3600, 600, 1200, 3), member("b", 0, 0, 7200, 0)],
        );
        let web = team(
            "web",
            1,
            0,
            0,
            vec![day("2026-11-24", 1, 0, 0, 2.0)],
            vec![member("c", 1800, 0, 0, 1)],
        );
        progress_of(&evaluation(vec![app, web]), nobody(), vec![])
    }

    #[test]
    fn adds_the_teams_up_in_total_by_day_and_by_team() {
        let progress = two_teams();
        assert_eq!((progress.merged.feat, progress.merged.fix), (4, 1));
        assert_eq!(progress.reverts, 1);
        assert_eq!(
            progress.cost_usd,
            Some(15.31),
            "9.555 + 3.75 + 2.0 to cents"
        );
        let days: Vec<_> = progress
            .by_day
            .iter()
            .map(|one| {
                (
                    one.date.as_str(),
                    one.merged.feat,
                    one.reverts,
                    one.cost_usd,
                )
            })
            .collect();
        assert_eq!(
            days,
            [
                ("2026-11-23", 2, 0, Some(9.56)),
                ("2026-11-24", 2, 1, Some(5.75))
            ],
            "a day adds up the teams that have it, oldest first"
        );
        let teams: Vec<_> = progress
            .by_team
            .iter()
            .map(|one| (one.team.as_str(), one.merged.feat, one.cost_usd))
            .collect();
        assert_eq!(teams, [("app", 3, Some(13.31)), ("web", 1, Some(2.0))]);
        assert!(progress.by_team[0].read_at.is_some());
        assert_eq!(progress.unavailable.len(), 1);
        assert_eq!(
            (progress.org.as_str(), progress.days, progress.from.as_str()),
            ("acme", 2, "2026-11-23")
        );
    }

    #[test]
    fn lists_the_members_of_every_team_and_counts_those_with_busy_time() {
        let progress = two_teams();
        let members: Vec<_> = progress
            .members
            .iter()
            .map(|one| {
                (
                    one.team.as_str(),
                    one.name.as_str(),
                    one.busy_seconds,
                    one.merged,
                )
            })
            .collect();
        assert_eq!(
            members,
            [
                ("app", "a", 3600, 3),
                ("app", "b", 0, 0),
                ("web", "c", 1800, 1)
            ]
        );
        assert_eq!(progress.members_busy, 2, "b was only idle");
    }

    #[test]
    fn utilization_is_busy_over_busy_and_idle_and_waiting_is_in_neither() {
        // busy 3600 + 0 + 1800 = 5400; idle 1200 + 7200 + 0 = 8400; waiting 600 is left out.
        let ratios = two_teams().ratios;
        assert_eq!(
            ratios.utilization,
            Some(0.391),
            "5400 / 13800 to thousandths"
        );
    }

    #[test]
    fn the_cost_per_feature_and_per_pull_request_are_of_the_whole_cost() {
        let ratios = two_teams().ratios;
        assert_eq!(
            ratios.cost_per_merged_feat_usd,
            Some(3.83),
            "15.305 over 4 features"
        );
        // 4 feat + 1 fix + 1 revert = 6 pull requests.
        assert_eq!(ratios.cost_per_merged_pr_usd, Some(2.55));
    }

    #[test]
    fn a_team_with_no_usage_known_has_no_cost_and_its_pull_requests_are_not_shared_one() {
        let uncosted = |days: Vec<serde_json::Value>| {
            days.into_iter()
                .map(|mut day| {
                    day.as_object_mut().unwrap().remove("costUsd");
                    day
                })
                .collect::<Vec<_>>()
        };
        let app = team(
            "app",
            3,
            1,
            1,
            uncosted(vec![
                day("2026-11-23", 2, 1, 0, 0.0),
                day("2026-11-24", 1, 0, 1, 0.0),
            ]),
            vec![],
        );
        let web = team(
            "web",
            1,
            0,
            0,
            vec![day("2026-11-24", 1, 0, 0, 2.0)],
            vec![],
        );
        let progress = progress_of(&evaluation(vec![app, web]), nobody(), vec![]);
        let cost_of = |name: &str| {
            progress
                .by_team
                .iter()
                .find(|one| one.team.as_str() == name)
                .unwrap()
                .cost_usd
        };
        assert_eq!(cost_of("app"), None, "not known is not 0");
        assert_eq!(cost_of("web"), Some(2.0));
        assert_eq!(
            progress.cost_usd,
            Some(2.0),
            "the cost of the teams that know theirs"
        );
        // The one pull request of the team with a cost, not the six of the other.
        assert_eq!(progress.ratios.cost_per_merged_pr_usd, Some(2.0));
        assert_eq!(progress.ratios.cost_per_merged_feat_usd, Some(2.0));
    }

    /// `team` with the usage it says it reports (a node of an earlier release says nothing).
    fn saying_usage(mut team: serde_json::Value, is_usage_known: bool) -> serde_json::Value {
        team.as_object_mut()
            .unwrap()
            .insert("usageKnown".into(), json!(is_usage_known));
        team
    }

    fn without_costs(mut team: serde_json::Value) -> serde_json::Value {
        for day in team["byDay"].as_array_mut().unwrap() {
            day.as_object_mut().unwrap().remove("costUsd");
        }
        team
    }

    #[test]
    fn an_org_where_no_team_knows_its_cost_has_no_cost_and_no_cost_on_a_day() {
        let app = without_costs(team(
            "app",
            1,
            0,
            0,
            vec![day("2026-11-24", 1, 0, 0, 0.0)],
            vec![],
        ));
        let progress = progress_of(&evaluation(vec![app]), nobody(), vec![]);
        assert_eq!(progress.cost_usd, None, "not known is not 0");
        assert!(progress.by_day.iter().all(|one| one.cost_usd.is_none()));
        assert_eq!(progress.by_team[0].cost_usd, None);
        assert_eq!(progress.ratios.cost_per_merged_pr_usd, None);
    }

    #[test]
    fn a_team_that_says_its_usage_is_known_has_a_cost_of_0_though_it_has_no_day() {
        let quiet = saying_usage(team("app", 0, 0, 0, vec![], vec![]), true);
        let progress = progress_of(&evaluation(vec![quiet]), nobody(), vec![]);
        assert_eq!(
            progress.by_team[0].cost_usd,
            Some(0.0),
            "known, and it spent nothing"
        );
        assert_eq!(progress.cost_usd, Some(0.0));
        let unknown = saying_usage(team("app", 0, 0, 0, vec![], vec![]), false);
        let progress = progress_of(&evaluation(vec![unknown]), nobody(), vec![]);
        assert_eq!(
            progress.by_team[0].cost_usd, None,
            "no activity does not make a cost known"
        );
        assert_eq!(progress.cost_usd, None);
    }

    #[test]
    fn a_node_of_an_earlier_release_is_known_by_a_day_with_a_cost() {
        let old = team(
            "app",
            1,
            0,
            0,
            vec![day("2026-11-24", 1, 0, 0, 3.0)],
            vec![],
        );
        let progress = progress_of(&evaluation(vec![old]), nobody(), vec![]);
        assert_eq!(progress.by_team[0].cost_usd, Some(3.0));
        assert_eq!(progress.cost_usd, Some(3.0));
    }

    #[test]
    fn a_day_has_a_cost_where_the_org_has_one_and_adds_only_the_teams_that_know_theirs() {
        let known = saying_usage(
            team(
                "app",
                1,
                0,
                0,
                vec![day("2026-11-24", 1, 0, 0, 2.5)],
                vec![],
            ),
            true,
        );
        let unknown = without_costs(team(
            "web",
            2,
            0,
            0,
            vec![day("2026-11-23", 2, 0, 0, 0.0)],
            vec![],
        ));
        let progress = progress_of(&evaluation(vec![known, unknown]), nobody(), vec![]);
        assert_eq!(
            progress.cost_usd,
            Some(2.5),
            "low by what the unknown team spent: a reader says so"
        );
        let costs: Vec<_> = progress
            .by_day
            .iter()
            .map(|one| (one.date.as_str(), one.cost_usd))
            .collect();
        assert_eq!(
            costs,
            [("2026-11-23", Some(0.0)), ("2026-11-24", Some(2.5))],
            "the day only the unknown team had is a day of the known team's nothing, not a day with no cost"
        );
    }

    #[test]
    fn a_ratio_without_a_whole_is_left_out() {
        let idle = team(
            "app",
            0,
            2,
            0,
            vec![day("2026-11-24", 0, 2, 0, 4.0)],
            vec![],
        );
        let ratios = progress_of(&evaluation(vec![idle]), nobody(), vec![]).ratios;
        assert_eq!(ratios.utilization, None, "no member reported");
        assert_eq!(ratios.cost_per_merged_feat_usd, None, "no feature merged");
        assert_eq!(ratios.cost_per_merged_pr_usd, Some(2.0));
        let nothing = team("app", 0, 0, 0, vec![], vec![member("a", 0, 5, 0, 0)]);
        let ratios = progress_of(&evaluation(vec![nothing]), nobody(), vec![]).ratios;
        assert_eq!(
            (ratios.utilization, ratios.cost_per_merged_pr_usd),
            (None, None),
            "waiting alone is no utilization, and nothing merged has no cost per pull request"
        );
        let none = progress_of(&evaluation(vec![]), nobody(), vec![]);
        assert_eq!(
            (none.cost_usd, none.members_busy),
            (None, 0),
            "no team, no cost known"
        );
        assert!(none.by_day.is_empty() && none.members.is_empty());
    }

    #[test]
    fn the_funding_and_the_thresholds_go_through_as_given() {
        let thresholds = vec![SourceThreshold {
            source: Id::parse("max").unwrap(),
            seven_day_threshold: 70,
        }];
        let progress = progress_of(&evaluation(vec![]), nobody(), thresholds.clone());
        assert_eq!(progress.thresholds, thresholds);
        assert_eq!(progress.funding, nobody());
    }

    #[test]
    fn answers_json_with_the_names_a_reader_uses_and_leaves_out_what_is_not_there() {
        let json = serde_json::to_value(two_teams()).unwrap();
        for name in [
            "org",
            "days",
            "from",
            "until",
            "generatedAt",
            "merged",
            "reverts",
            "byDay",
            "byTeam",
            "members",
            "membersBusy",
            "costUsd",
            "ratios",
            "funding",
            "thresholds",
            "unavailable",
        ] {
            assert!(json.get(name).is_some(), "{name}");
        }
        assert_eq!(json["ratios"]["costPerMergedFeatUsd"], 3.83);
        let idle = team("app", 0, 2, 0, vec![], vec![]);
        let json =
            serde_json::to_value(progress_of(&evaluation(vec![idle]), nobody(), vec![])).unwrap();
        assert!(
            json["ratios"].get("utilization").is_none(),
            "left out, never null"
        );
        assert!(json["byTeam"][0].get("readAt").is_some());
    }
}

#[cfg(test)]
mod sample_tests {
    use super::*;
    use agency_proto::effort::{ByWorkType, Effort, TeamEffort, TypeUsage};
    use agency_proto::evaluation::TeamUnavailable;
    use agency_proto::funding_overview::{
        FundingCard, FundingNode, NodeFundingEntry, NodeFundingState,
    };
    use agency_proto::org::{Allocation, OrgDefinition, Root, TeamPlace, TeamPlan};
    use agency_proto::AccountKey;

    /// The sample's funding: one source of this node at 62 percent of its week.
    fn sample_funding() -> FundingOverview {
        let card = serde_json::from_value::<FundingCard>(serde_json::json!({
            "id": "max", "label": "Max", "kind": "subscription",
            "windows": [{"name": "sevenDay", "lengthHours": 168, "utilization": 62, "resetsAt": "2026-11-27T00:00:00Z"}],
            "readAt": "2026-11-24T11:55:00Z", "sameAs": []
        }))
        .unwrap();
        FundingOverview {
            nodes: vec![NodeFundingEntry {
                node: FundingNode {
                    origin: "https://alice.example".into(),
                    label: "alice".into(),
                },
                is_home: true,
                state: NodeFundingState::Read {
                    sources: vec![card],
                },
            }],
        }
    }

    #[test]
    fn the_shared_sample_is_what_the_evaluation_sample_adds_up_to() {
        let evaluation: Evaluation =
            serde_json::from_str(include_str!("../../../testdata/evaluation.sample.json")).unwrap();
        let thresholds = vec![SourceThreshold {
            source: Id::parse("max").unwrap(),
            seven_day_threshold: 80,
        }];
        let mut made = progress_of(&evaluation, sample_funding(), thresholds);
        // The plan part: app has a plan, a cost by type and a spend; docs has none of them, and its effort is not told.
        let plan = TeamPlan::new(
            Allocation {
                new_feature: 60,
                improvement: 10,
                maintenance: 15,
                debt: 10,
                incident: 5,
            },
            15,
        );
        let root = Root::new(
            Id::parse("alice").unwrap(),
            AccountKey::from_seed([1; 32]).public(),
        );
        let definition = OrgDefinition::new(
            Id::parse("acme").unwrap(),
            "Acme".into(),
            root,
            "2026-11-24T12:00:00Z".into(),
        )
        .with_teams(vec![
            TeamPlace::new(Id::parse("app").unwrap(), "app", "https://node.example")
                .with_plan(Some(plan)),
            TeamPlace::new(Id::parse("docs").unwrap(), "docs", "https://node.example"),
        ]);
        let usage = |cost_usd: f64| TypeUsage {
            cost_usd,
            ..TypeUsage::default()
        };
        let effort = Effort {
            org: Id::parse("acme").unwrap(),
            days: evaluation.days,
            from: evaluation.from.clone(),
            until: evaluation.until.clone(),
            generated_at: evaluation.generated_at.clone(),
            teams: vec![TeamEffort {
                team: Id::parse("app").unwrap(),
                from: evaluation.from.clone(),
                until: evaluation.until.clone(),
                by_type: ByWorkType {
                    new_feature: usage(3.75),
                    improvement: usage(0.0),
                    maintenance: usage(9.55),
                    debt: usage(0.0),
                    incident: usage(0.0),
                    unclassified: usage(0.0),
                },
                by_day: vec![],
            }],
            unavailable: vec![TeamUnavailable::new(
                Id::parse("docs").unwrap(),
                "its node does not serve effort",
            )],
        };
        let spends = BTreeMap::from([
            (Id::parse("app").unwrap(), Some(13.3)),
            (Id::parse("docs").unwrap(), None),
        ]);
        crate::progress_plan::add_plans(
            &mut made,
            &definition,
            &effort,
            &agency_proto::Date::parse("2026-11-23").unwrap(),
            &spends,
        );
        if std::env::var_os("AGENCY_WRITE_FIXTURES").is_some() {
            let text = serde_json::to_string_pretty(&made).unwrap() + "\n";
            std::fs::write(
                concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../testdata/progress.sample.json"
                ),
                text,
            )
            .unwrap();
        }
        let kept: serde_json::Value =
            serde_json::from_str(include_str!("../../../testdata/progress.sample.json")).unwrap();
        assert_eq!(serde_json::to_value(&made).unwrap(), kept);
    }
}
