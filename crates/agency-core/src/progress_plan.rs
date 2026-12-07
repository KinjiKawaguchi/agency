//! What the org intends for each team beside what was measured (docs/protocol.md, "Progress"): the team's plan, its
//! cost by work type from `Effort`, the measured split in whole percents, and this week's spend against the weekly
//! budget. It adds nothing of its own to what `Effort` and the budget status say: the split is the rounding of the
//! costs a screen can also read, and the state is the budget status's.
use crate::budget::status;
use crate::client::membership;
use crate::error::Result;
use crate::node::Node;
use crate::progress::{cents, quotient};
use agency_proto::effort::{ByWorkType, Effort};
use agency_proto::org::{Allocation, OrgDefinition};
use agency_proto::progress::OrgProgress;
use agency_proto::{Date, Id};
use std::collections::BTreeMap;

/// The org's definition for a progress read by the node's account: not found when the account is not a member.
pub fn definition_for_plans(node: &Node, org: &Id) -> Result<OrgDefinition> {
    Ok(membership(node, org)?.0.body)
}

/// The classified costs (new feature, improvement, maintenance, debt, incident) as whole percents that add up to 100,
/// by the largest remainder (a tie goes to the earlier type). Nothing when they add up to nothing.
pub fn rounded_split(costs: [f64; 5]) -> Option<Allocation> {
    let total: f64 = costs.iter().sum();
    if total <= 0.0 {
        return None;
    }
    let exact: Vec<f64> = costs.iter().map(|cost| cost / total * 100.0).collect();
    let mut split: [u32; 5] = std::array::from_fn(|at| exact[at].floor() as u32);
    let mut left = 100 - split.iter().sum::<u32>();
    let mut by_remainder: Vec<usize> = (0..5).collect();
    by_remainder.sort_by(|a, b| {
        let (a_rest, b_rest) = (exact[*a].fract(), exact[*b].fract());
        b_rest.total_cmp(&a_rest).then(a.cmp(b))
    });
    for at in by_remainder {
        if left == 0 {
            break;
        }
        split[at] += 1;
        left -= 1;
    }
    Some(Allocation {
        new_feature: split[0],
        improvement: split[1],
        maintenance: split[2],
        debt: split[3],
        incident: split[4],
    })
}

fn classified(costs: &ByWorkType<f64>) -> [f64; 5] {
    [
        costs.new_feature,
        costs.improvement,
        costs.maintenance,
        costs.debt,
        costs.incident,
    ]
}

fn rounded(costs: &ByWorkType<f64>) -> ByWorkType<f64> {
    ByWorkType {
        new_feature: cents(costs.new_feature),
        improvement: cents(costs.improvement),
        maintenance: cents(costs.maintenance),
        debt: cents(costs.debt),
        incident: cents(costs.incident),
        unclassified: cents(costs.unclassified),
    }
}

/// Puts the plans, the cost by work type, the measured split and this week's budget into `progress`. A team whose
/// effort is not in `effort` has no `costByType` or `share`, and one whose spend is `None` in `spends` has no
/// `weekSpendUsd` or `budgetState`: unknown is left out, never zero.
pub fn add_plans(
    progress: &mut OrgProgress,
    doc: &OrgDefinition,
    effort: &Effort,
    start: &Date,
    spends: &BTreeMap<Id, Option<f64>>,
) {
    let mut org_costs = ByWorkType::<f64>::default();
    let mut any = false;
    for team in &mut progress.by_team {
        team.plan = doc.team(&team.team).and_then(|place| place.plan);
        let found = effort.teams.iter().find(|one| one.team == team.team);
        // `Evaluation` counts a team whose runtime reports no usage as a cost of 0, which is not a cost of 0: it is not
        // known. It is known when the effort has the team (which needs the usage), or when a cost was told that is not 0.
        if found.is_none() && team.cost_usd.is_none_or(|cost| cost == 0.0) {
            team.cost_usd = None;
        }
        if let Some(found) = found {
            let by_type = &found.by_type;
            let costs = ByWorkType {
                new_feature: by_type.new_feature.cost_usd,
                improvement: by_type.improvement.cost_usd,
                maintenance: by_type.maintenance.cost_usd,
                debt: by_type.debt.cost_usd,
                incident: by_type.incident.cost_usd,
                unclassified: by_type.unclassified.cost_usd,
            };
            team.share = rounded_split(classified(&costs));
            org_costs = ByWorkType {
                new_feature: org_costs.new_feature + costs.new_feature,
                improvement: org_costs.improvement + costs.improvement,
                maintenance: org_costs.maintenance + costs.maintenance,
                debt: org_costs.debt + costs.debt,
                incident: org_costs.incident + costs.incident,
                unclassified: org_costs.unclassified + costs.unclassified,
            };
            team.cost_by_type = Some(rounded(&costs));
            any = true;
        }
        if let Some(week) = status(doc, start.clone(), &team.team, spends) {
            if !week.team.partial {
                team.week_spend_usd = Some(cents(week.team.spent_usd));
                team.budget_state = team.plan.as_ref().map(|_| week.team.state);
            }
        }
    }
    // The ratios of cost are over the teams whose cost is known: what a team that cost nothing that is known did is not
    // divided into the cost of the others.
    let known: Vec<&agency_proto::progress::TeamProgress> = progress
        .by_team
        .iter()
        .filter(|team| team.cost_usd.is_some())
        .collect();
    let (mut feat, mut merged, mut reverts) = (0u32, 0u32, 0u32);
    for team in &known {
        feat += team.merged.feat;
        merged += team.merged.total();
        reverts += team.reverts;
    }
    let cost: f64 = known.iter().filter_map(|team| team.cost_usd).sum();
    progress.ratios.cost_per_merged_feat_usd = quotient(cost, f64::from(feat)).map(cents);
    progress.ratios.cost_per_merged_pr_usd = quotient(cost, f64::from(merged + reverts)).map(cents);
    progress.cost_by_type = any.then(|| rounded(&org_costs));
    progress.effort_unavailable = effort.unavailable.clone();
    progress.week_start = Some(start.clone());
    // The org's part is the one a planned team's status gives: the status counts the team it is asked for toward
    // `partial`, and an unplanned team whose spend is not known is no planned team's.
    progress.budget = doc
        .teams()
        .find(|place| place.plan.is_some())
        .and_then(|place| status(doc, start.clone(), &place.id, spends))
        .map(|week| week.org);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::progress_of;
    use agency_proto::budget::BudgetState;
    use agency_proto::effort::{TeamEffort, TypeUsage};
    use agency_proto::evaluation::{Evaluation, TeamUnavailable};
    use agency_proto::funding_overview::FundingOverview;
    use agency_proto::org::{Root, TeamPlace, TeamPlan};
    use agency_proto::{AccountKey, Timestamp};
    use serde_json::json;

    fn id(raw: &str) -> Id {
        Id::parse(raw).unwrap()
    }

    fn start() -> Date {
        Date::parse("2026-11-23").unwrap()
    }

    fn plan(cap: u32) -> TeamPlan {
        TeamPlan::new(
            Allocation {
                new_feature: 100,
                improvement: 0,
                maintenance: 0,
                debt: 0,
                incident: 0,
            },
            cap,
        )
    }

    fn org(teams: &[(&str, Option<u32>)]) -> OrgDefinition {
        let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
        OrgDefinition::new(
            id("acme"),
            "Acme".into(),
            root,
            "2026-11-24T12:00:00Z".into(),
        )
        .with_teams(
            teams
                .iter()
                .map(|(name, cap)| {
                    TeamPlace::new(id(name), *name, "https://node.example").with_plan(cap.map(plan))
                })
                .collect(),
        )
    }

    fn progress(teams: &[&str]) -> OrgProgress {
        let counts = json!({"feat": 0, "fix": 0, "refactor": 0, "docs": 0, "test": 0, "chore": 0, "other": 0});
        let one = |name: &str| {
            json!({"team": name, "from": "2026-11-23", "until": "2026-11-24",
                   "summary": {"merged": counts, "mainRedSeconds": 0, "longestRedSeconds": 0, "reverts": 0},
                   "byDay": [], "participants": []})
        };
        let evaluation: Evaluation = serde_json::from_value(json!({
            "org": "acme", "days": 2, "from": "2026-11-23", "until": "2026-11-24",
            "generatedAt": "2026-11-24T12:00:00Z",
            "teams": teams.iter().map(|name| one(name)).collect::<Vec<_>>(),
            "unavailable": []
        }))
        .unwrap();
        progress_of(&evaluation, FundingOverview { nodes: vec![] }, vec![])
    }

    /// The progress of teams with a cost each, as `Evaluation` gives them.
    fn progress_with_costs(teams: &[(&str, f64)]) -> OrgProgress {
        let with: Vec<(&str, u32, f64)> =
            teams.iter().map(|(name, cost)| (*name, 0, *cost)).collect();
        progress_with_merges(&with)
    }

    /// The progress of teams, each with the features it merged and its cost over the period (one day).
    fn progress_with_merges(teams: &[(&str, u32, f64)]) -> OrgProgress {
        let counts = |feat: u32| json!({"feat": feat, "fix": 0, "refactor": 0, "docs": 0, "test": 0, "chore": 0, "other": 0});
        let one = |name: &str, feat: u32, cost: f64| {
            json!({"team": name, "from": "2026-11-23", "until": "2026-11-24",
                   "summary": {"merged": counts(feat), "mainRedSeconds": 0, "longestRedSeconds": 0, "reverts": 0},
                   "byDay": [{"date": "2026-11-24", "merged": counts(feat), "reverts": 0, "mainRedSeconds": 0,
                              "costUsd": cost, "prLeadSeconds": [], "issueLeadSeconds": []}],
                   "participants": []})
        };
        let evaluation: Evaluation = serde_json::from_value(json!({
            "org": "acme", "days": 2, "from": "2026-11-23", "until": "2026-11-24",
            "generatedAt": "2026-11-24T12:00:00Z",
            "teams": teams.iter().map(|(name, feat, cost)| one(name, *feat, *cost)).collect::<Vec<_>>(),
            "unavailable": []
        }))
        .unwrap();
        progress_of(&evaluation, FundingOverview { nodes: vec![] }, vec![])
    }

    fn usage(cost_usd: f64) -> TypeUsage {
        TypeUsage {
            cost_usd,
            ..TypeUsage::default()
        }
    }

    /// `[new feature, improvement, maintenance, debt, incident, unclassified]`.
    fn team_effort(name: &str, costs: [f64; 6]) -> TeamEffort {
        TeamEffort {
            team: id(name),
            from: start(),
            until: Date::parse("2026-11-24").unwrap(),
            by_type: ByWorkType {
                new_feature: usage(costs[0]),
                improvement: usage(costs[1]),
                maintenance: usage(costs[2]),
                debt: usage(costs[3]),
                incident: usage(costs[4]),
                unclassified: usage(costs[5]),
            },
            by_day: vec![],
        }
    }

    fn effort(teams: Vec<TeamEffort>, unavailable: Vec<TeamUnavailable>) -> Effort {
        Effort {
            org: id("acme"),
            days: 2,
            from: start(),
            until: Date::parse("2026-11-24").unwrap(),
            generated_at: Timestamp::parse("2026-11-24T12:00:00Z").unwrap(),
            teams,
            unavailable,
        }
    }

    #[test]
    fn a_split_is_whole_percents_that_add_up_to_100_by_the_largest_remainder() {
        let split = |costs: [f64; 5]| {
            rounded_split(costs).map(|one| {
                [
                    one.new_feature,
                    one.improvement,
                    one.maintenance,
                    one.debt,
                    one.incident,
                ]
            })
        };
        assert_eq!(
            split([60.0, 10.0, 15.0, 10.0, 5.0]),
            Some([60, 10, 15, 10, 5])
        );
        assert_eq!(
            split([1.0, 1.0, 1.0, 0.0, 0.0]),
            Some([34, 33, 33, 0, 0]),
            "a tie goes to the earlier type"
        );
        assert_eq!(
            split([12.34, 56.78, 9.01, 0.5, 21.37]),
            Some([12, 57, 9, 1, 21])
        );
        assert_eq!(split([0.0; 5]), None);
    }

    #[test]
    fn the_orgs_cost_by_type_adds_up_the_teams_whose_effort_is_known_and_the_others_are_named() {
        let mut answer = progress(&["app", "web", "far"]);
        let definition = org(&[("app", Some(50)), ("web", None), ("far", Some(10))]);
        let known = effort(
            vec![
                team_effort("app", [10.0, 0.0, 5.0, 0.0, 0.0, 5.0]),
                team_effort("web", [2.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
            ],
            vec![TeamUnavailable {
                team: id("far"),
                reason: "its node did not answer".into(),
            }],
        );
        let spends: BTreeMap<Id, Option<f64>> = [
            (id("app"), Some(44.0)),
            (id("web"), Some(1.0)),
            (id("far"), None),
        ]
        .into();
        add_plans(&mut answer, &definition, &known, &start(), &spends);
        let org_costs = answer.cost_by_type.unwrap();
        assert_eq!(
            (
                org_costs.new_feature,
                org_costs.maintenance,
                org_costs.unclassified
            ),
            (12.0, 5.0, 5.0)
        );
        let (app, web, far) = (&answer.by_team[0], &answer.by_team[1], &answer.by_team[2]);
        assert_eq!(app.plan, Some(plan(50)));
        assert_eq!(
            app.share.as_ref().unwrap().new_feature,
            67,
            "10 of 15 classified"
        );
        assert_eq!(app.week_spend_usd, Some(44.0));
        assert_eq!(
            app.budget_state,
            Some(BudgetState::Warning),
            "44 of 50 is 88 percent"
        );
        assert!(web.plan.is_none() && web.budget_state.is_none());
        assert_eq!(web.week_spend_usd, Some(1.0));
        assert!(far.cost_by_type.is_none() && far.share.is_none());
        assert!(far.week_spend_usd.is_none() && far.budget_state.is_none());
        assert_eq!(answer.effort_unavailable.len(), 1);
        assert_eq!(answer.week_start, Some(start()));
        let budget = answer.budget.unwrap();
        assert_eq!(
            budget.cap_usd,
            Some(60),
            "the budgets of the two planned teams"
        );
        assert!(budget.partial, "far's spend is not known");
    }

    #[test]
    fn the_orgs_budget_is_partial_only_when_a_planned_teams_spend_is_not_known() {
        // An unplanned team comes first and its spend is not known; the planned team's is.
        let mut answer = progress(&["docs", "app"]);
        let definition = org(&[("docs", None), ("app", Some(50))]);
        let spends: BTreeMap<Id, Option<f64>> =
            [(id("docs"), None), (id("app"), Some(10.0))].into();
        add_plans(
            &mut answer,
            &definition,
            &effort(vec![], vec![]),
            &start(),
            &spends,
        );
        let budget = answer.budget.unwrap();
        assert_eq!((budget.cap_usd, budget.spent_usd), (Some(50), 10.0));
        assert!(
            !budget.partial,
            "docs has no plan: its spend is no part of the org's budget"
        );
        // The planned team's own spend not known: partial.
        let mut answer = progress(&["docs", "app"]);
        let spends: BTreeMap<Id, Option<f64>> = [(id("docs"), Some(1.0)), (id("app"), None)].into();
        add_plans(
            &mut answer,
            &definition,
            &effort(vec![], vec![]),
            &start(),
            &spends,
        );
        assert!(answer.budget.unwrap().partial);
    }

    #[test]
    fn when_no_teams_effort_is_known_the_org_and_the_teams_have_no_cost_by_type() {
        let mut answer = progress(&["app", "web"]);
        let none_known = effort(
            vec![],
            vec![
                TeamUnavailable {
                    team: id("app"),
                    reason: "its node did not answer".into(),
                },
                TeamUnavailable {
                    team: id("web"),
                    reason: "its node did not answer".into(),
                },
            ],
        );
        add_plans(
            &mut answer,
            &org(&[("app", None), ("web", None)]),
            &none_known,
            &start(),
            &BTreeMap::new(),
        );
        assert!(answer.cost_by_type.is_none(), "not zero: nothing is known");
        assert!(answer
            .by_team
            .iter()
            .all(|team| team.cost_by_type.is_none() && team.share.is_none()));
        assert_eq!(answer.effort_unavailable.len(), 2);
    }

    #[test]
    fn a_cost_that_is_0_because_it_is_not_known_is_left_out_and_a_cost_that_is_known_stays() {
        // `Evaluation` counts a team whose runtime reports no usage as a cost of 0. Of three teams with a cost of 0 in
        // it, `known` has its effort (the usage was read: a real 0), `far` has none (not known), and `paid` has a cost
        // that is not 0 whatever its effort says.
        let mut answer = progress_with_costs(&[("known", 0.0), ("far", 0.0), ("paid", 5.0)]);
        let known_effort = effort(
            vec![team_effort("known", [0.0; 6])],
            vec![
                TeamUnavailable {
                    team: id("far"),
                    reason: "its runtime reports no usage".into(),
                },
                TeamUnavailable {
                    team: id("paid"),
                    reason: "its node does not serve effort".into(),
                },
            ],
        );
        add_plans(
            &mut answer,
            &org(&[("known", None), ("far", None), ("paid", None)]),
            &known_effort,
            &start(),
            &BTreeMap::new(),
        );
        let costs: Vec<_> = answer.by_team.iter().map(|team| team.cost_usd).collect();
        assert_eq!(
            costs,
            [Some(0.0), None, Some(5.0)],
            "a real 0 is 0, an unknown one is left out"
        );
        let said = serde_json::to_value(&answer.by_team[1]).unwrap();
        assert!(said.get("costUsd").is_none(), "{said}");
    }

    #[test]
    fn the_ratios_of_cost_are_over_the_teams_whose_cost_is_known() {
        // `app` merged 2 features and cost 10 dollars; `far` merged 8 and its cost is not known.
        let mut answer = progress_with_merges(&[("app", 2, 10.0), ("far", 8, 0.0)]);
        let one = effort(
            vec![team_effort("app", [10.0, 0.0, 0.0, 0.0, 0.0, 0.0])],
            vec![TeamUnavailable {
                team: id("far"),
                reason: "its runtime reports no usage".into(),
            }],
        );
        add_plans(
            &mut answer,
            &org(&[("app", None), ("far", None)]),
            &one,
            &start(),
            &BTreeMap::new(),
        );
        assert_eq!(
            answer.ratios.cost_per_merged_feat_usd,
            Some(5.0),
            "10 dollars over the 2 features of the team that is known, not over 10"
        );
        assert_eq!(answer.ratios.cost_per_merged_pr_usd, Some(5.0));
        assert_eq!(answer.cost_usd, Some(10.0));
    }

    #[test]
    fn a_team_with_no_classified_cost_has_costs_and_no_split() {
        let mut answer = progress(&["app"]);
        let only_unclassified = effort(
            vec![team_effort("app", [0.0, 0.0, 0.0, 0.0, 0.0, 8.0])],
            vec![],
        );
        add_plans(
            &mut answer,
            &org(&[("app", None)]),
            &only_unclassified,
            &start(),
            &[(id("app"), Some(0.0))].into(),
        );
        let team = &answer.by_team[0];
        assert_eq!(team.cost_by_type.unwrap().unclassified, 8.0);
        assert!(team.share.is_none());
        assert_eq!(
            team.week_spend_usd,
            Some(0.0),
            "a spend that was read as zero is zero"
        );
        assert!(answer.budget.is_none(), "no plan, no org budget");
    }
}
