//! A plan for each team made from what the node measured: the split of the team's cost by work type over a period, and
//! the weekly budget at the period's average plus a margin (`agency plan-suggest`). It only says what the plan would
//! be; the root signs them with `agency team-plan`, all in one version and with one signature.
use agency_core::progress_plan::rounded_split;
use agency_proto::effort::Effort;
use agency_proto::evaluation::TeamUnavailable;
use agency_proto::org::{printable, Allocation, TeamPlan, MAX_WEEKLY_BUDGET_USD};
use agency_proto::{Date, Id};
use serde::{Deserialize, Serialize};
use std::fmt::Write;

/// What a plan for one team would say.
#[derive(Clone, Debug, PartialEq)]
pub struct TeamSuggestion {
    pub team: Id,
    /// The team's whole cost in the period, what was not classified included.
    pub cost_usd: f64,
    /// The share of that cost that no work type was found for (work not merged yet, reverts), in percent.
    pub unclassified_percent: f64,
    /// Whole percents for the five types, adding up to 100; none when no cost was classified, so there is no split.
    pub allocation: Option<Allocation>,
    /// The period's cost for a week.
    pub weekly_average_usd: f64,
    /// The average plus the margin, rounded up to whole dollars and held to the most a plan may say.
    pub weekly_budget_usd: u32,
}

impl TeamSuggestion {
    /// The plan this suggestion would sign: none for a team with no split or no cost to budget.
    pub fn plan(&self) -> Option<TeamPlan> {
        let allocation = self.allocation.clone()?;
        (self.weekly_budget_usd > 0).then(|| TeamPlan::new(allocation, self.weekly_budget_usd))
    }
}

/// The plan each team of `effort` would have: the split of its classified cost, and a weekly budget of the period's
/// weekly average plus `margin_percent`.
pub fn suggest(effort: &Effort, margin_percent: u32) -> Vec<TeamSuggestion> {
    let weeks = f64::from(effort.days) / 7.0;
    effort
        .teams
        .iter()
        .map(|team| {
            let by_type = &team.by_type;
            let classified_costs = [
                by_type.new_feature.cost_usd,
                by_type.improvement.cost_usd,
                by_type.maintenance.cost_usd,
                by_type.debt.cost_usd,
                by_type.incident.cost_usd,
            ];
            let unclassified = by_type.unclassified.cost_usd;
            let cost_usd = classified_costs.iter().sum::<f64>() + unclassified;
            let weekly_average_usd = cost_usd / weeks;
            // A hair under, so that a sum that is whole in dollars is not pushed to the next one by floating point.
            let budget =
                (weekly_average_usd * f64::from(100 + margin_percent) / 100.0 - 1e-9).ceil();
            TeamSuggestion {
                team: team.team.clone(),
                cost_usd,
                unclassified_percent: if cost_usd > 0.0 {
                    unclassified / cost_usd * 100.0
                } else {
                    0.0
                },
                allocation: rounded_split(classified_costs),
                weekly_average_usd,
                weekly_budget_usd: budget.min(f64::from(MAX_WEEKLY_BUDGET_USD)) as u32,
            }
        })
        .collect()
}

/// The plans in one command: `agency team-plan` with a `--plan` for each team, which sets them all in one version, with
/// one signature. Each is `<team>=<new feature>/<improvement>/<maintenance>/<debt>/<incident>/<weekly budget>`.
pub fn plans_command(org: &str, plans: &[(Id, TeamPlan)]) -> String {
    let mut line = format!("agency team-plan --org {org}");
    for (team, plan) in plans {
        let split = &plan.allocation;
        let _ = write!(
            line,
            " --plan {team}={}/{}/{}/{}/{}/{}",
            split.new_feature,
            split.improvement,
            split.maintenance,
            split.debt,
            split.incident,
            plan.weekly_budget_usd
        );
    }
    line
}

/// One `--plan` of `agency team-plan`, written as `plans_command` writes it.
pub fn parse_plan(text: &str) -> Result<(Id, TeamPlan), String> {
    let (team, numbers) = text
        .split_once('=')
        .ok_or_else(|| format!("{text:?} is not <team>=<new feature>/<improvement>/<maintenance>/<debt>/<incident>/<weekly budget>"))?;
    let team = Id::parse(team).map_err(|_| format!("{team:?} is not a team id"))?;
    let numbers: Vec<u32> = numbers
        .split('/')
        .map(|one| {
            one.parse::<u32>()
                .map_err(|_| format!("{one:?} is not a whole number (in the plan of {team})"))
        })
        .collect::<Result<_, _>>()?;
    let [new_feature, improvement, maintenance, debt, incident, weekly_budget_usd] = numbers[..]
    else {
        return Err(format!(
            "the plan of {team} has {} numbers, not the six it takes: five percents and the weekly budget",
            numbers.len()
        ));
    };
    Ok((
        team,
        TeamPlan::new(
            Allocation {
                new_feature,
                improvement,
                maintenance,
                debt,
                incident,
            },
            weekly_budget_usd,
        ),
    ))
}

/// What `agency plan-suggest --json` prints, and what `agency team-plan --from` reads: the plan each team would have, and
/// the numbers it is made of.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestedPlans {
    pub org: Id,
    pub days: u32,
    pub margin_percent: u32,
    pub from: Date,
    pub until: Date,
    pub teams: Vec<SuggestedTeam>,
    /// The teams whose effort could not be had.
    #[serde(default)]
    pub unavailable: Vec<TeamUnavailable>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestedTeam {
    pub team: Id,
    pub cost_usd: f64,
    pub unclassified_percent: f64,
    pub weekly_average_usd: f64,
    /// The plan this team would have; left out when no cost was classified, so there is no split to start from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<TeamPlan>,
}

/// The suggestions as the data `agency team-plan --from` reads.
pub fn suggested_plans(org: &Id, effort: &Effort, margin_percent: u32) -> SuggestedPlans {
    SuggestedPlans {
        org: org.clone(),
        days: effort.days,
        margin_percent,
        from: effort.from.clone(),
        until: effort.until.clone(),
        teams: suggest(effort, margin_percent)
            .into_iter()
            .map(|one| SuggestedTeam {
                plan: one.plan(),
                team: one.team,
                cost_usd: one.cost_usd,
                unclassified_percent: one.unclassified_percent,
                weekly_average_usd: one.weekly_average_usd,
            })
            .collect(),
        unavailable: effort.unavailable.clone(),
    }
}

/// The suggestions as a table for a person (and for a comment on an issue), then the one command that would sign every
/// plan together, then the teams that have no numbers.
pub fn render(org: &str, effort: &Effort, margin_percent: u32) -> String {
    let suggestions = suggest(effort, margin_percent);
    let mut out = String::new();
    let _ = writeln!(
        out,
        "Plan from what was measured, {org}, {} days ({} to {}); budget = weekly average + {margin_percent}%\n",
        effort.days,
        effort.from.as_str(),
        effort.until.as_str()
    );
    let _ = writeln!(
        out,
        "| Team | Cost | New feature | Improvement | Maintenance | Debt | Incident | Unclassified | Weekly average | Weekly budget |"
    );
    let _ = writeln!(out, "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for one in &suggestions {
        let percents = one.allocation.as_ref().map_or_else(
            || vec!["-".to_owned(); 5],
            |split| {
                [
                    split.new_feature,
                    split.improvement,
                    split.maintenance,
                    split.debt,
                    split.incident,
                ]
                .iter()
                .map(|percent| format!("{percent}%"))
                .collect()
            },
        );
        let _ = writeln!(
            out,
            "| {} | ${:.2} | {} | {:.0}% | ${:.2} | ${} |",
            one.team,
            one.cost_usd,
            percents.join(" | "),
            one.unclassified_percent,
            one.weekly_average_usd,
            one.weekly_budget_usd
        );
    }
    let plans: Vec<(Id, TeamPlan)> = suggestions
        .iter()
        .filter_map(|one| Some((one.team.clone(), one.plan()?)))
        .collect();
    if !plans.is_empty() {
        let _ = writeln!(
            out,
            "\nTo sign all of them together, in one version with one signature (the root's node):\n{}",
            plans_command(org, &plans)
        );
    }
    for one in suggestions.iter().filter(|one| one.plan().is_none()) {
        let _ = writeln!(
            out,
            "\n{}: no cost was classified in these days, so there is no split to start from",
            one.team
        );
    }
    for gone in &effort.unavailable {
        let _ = writeln!(
            out,
            "\n{}: not measured: {}",
            gone.team,
            printable(&gone.reason)
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::effort::{ByWorkType, TeamEffort, TypeUsage};
    use agency_proto::evaluation::TeamUnavailable;
    use agency_proto::{Date, Timestamp};

    fn usage(cost_usd: f64) -> TypeUsage {
        TypeUsage {
            cost_usd,
            ..TypeUsage::default()
        }
    }

    /// A team whose cost over the period is `[new feature, improvement, maintenance, debt, incident, unclassified]`.
    fn team(name: &str, costs: [f64; 6]) -> TeamEffort {
        TeamEffort {
            team: Id::parse(name).unwrap(),
            from: Date::parse("2026-11-03").unwrap(),
            until: Date::parse("2026-11-30").unwrap(),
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

    fn effort(days: u32, teams: Vec<TeamEffort>) -> Effort {
        Effort {
            org: Id::parse("acme").unwrap(),
            days,
            from: Date::parse("2026-11-03").unwrap(),
            until: Date::parse("2026-11-30").unwrap(),
            generated_at: Timestamp::parse("2026-12-01T00:00:00Z").unwrap(),
            teams,
            unavailable: vec![],
        }
    }

    #[test]
    fn the_budget_is_the_weekly_average_plus_the_margin_rounded_up() {
        // 280 dollars in 28 days is 70 a week.
        let one = effort(28, vec![team("app", [140.0, 0.0, 70.0, 28.0, 14.0, 28.0])]);
        let plan = &suggest(&one, 25)[0];
        assert_eq!(plan.cost_usd, 280.0);
        assert!((plan.weekly_average_usd - 70.0).abs() < 1e-9);
        assert_eq!(plan.weekly_budget_usd, 88, "87.5 up");
        assert_eq!(
            suggest(&one, 0)[0].weekly_budget_usd,
            70,
            "a whole sum stays"
        );
        assert_eq!(suggest(&one, 100)[0].weekly_budget_usd, 140);
        // 14 days: the average is of the weeks there were.
        let fortnight = effort(14, vec![team("app", [140.0, 0.0, 0.0, 0.0, 0.0, 0.0])]);
        assert_eq!(suggest(&fortnight, 0)[0].weekly_budget_usd, 70);
    }

    #[test]
    fn a_sum_that_is_whole_in_dollars_is_not_pushed_up_by_floating_point() {
        let one = effort(
            7,
            vec![team(
                "app",
                [1.000_000_000_000_000_2, 0.0, 0.0, 0.0, 0.0, 0.0],
            )],
        );
        assert_eq!(suggest(&one, 0)[0].weekly_budget_usd, 1);
    }

    #[test]
    fn what_was_not_classified_is_spent_but_has_no_share_in_the_split() {
        let one = effort(28, vec![team("app", [50.0, 0.0, 50.0, 0.0, 0.0, 100.0])]);
        let plan = &suggest(&one, 0)[0];
        let split = plan.allocation.as_ref().unwrap();
        assert_eq!(
            (split.new_feature, split.maintenance, split.total()),
            (50, 50, 100)
        );
        assert_eq!(plan.unclassified_percent, 50.0);
        assert_eq!(
            plan.weekly_budget_usd, 50,
            "the 200 dollars of the period are 50 a week"
        );
    }

    #[test]
    fn a_team_with_no_classified_cost_has_no_split_and_one_with_no_cost_no_percent() {
        let both = effort(
            28,
            vec![
                team("app", [0.0, 0.0, 0.0, 0.0, 0.0, 40.0]),
                team("web", [0.0; 6]),
            ],
        );
        let plans = suggest(&both, 25);
        assert_eq!(plans[0].allocation, None);
        assert_eq!(plans[0].unclassified_percent, 100.0);
        assert_eq!(plans[1].allocation, None);
        assert_eq!(plans[1].unclassified_percent, 0.0);
        assert_eq!(plans[1].weekly_budget_usd, 0);
    }

    #[test]
    fn the_budget_is_held_to_the_most_a_plan_may_say() {
        let big = effort(7, vec![team("app", [5_000_000.0, 0.0, 0.0, 0.0, 0.0, 0.0])]);
        assert_eq!(
            suggest(&big, 25)[0].weekly_budget_usd,
            MAX_WEEKLY_BUDGET_USD
        );
    }

    #[test]
    fn the_table_names_each_team_and_the_one_command_that_signs_them_together() {
        let mut one = effort(
            28,
            vec![
                team("app", [140.0, 0.0, 70.0, 28.0, 14.0, 28.0]),
                team("web", [10.0, 10.0, 0.0, 0.0, 0.0, 0.0]),
                team("quiet", [0.0, 0.0, 0.0, 0.0, 0.0, 12.0]),
            ],
        );
        one.unavailable.push(TeamUnavailable {
            team: Id::parse("far").unwrap(),
            reason: "no \u{202e}numbers".into(),
        });
        let text = render("acme", &one, 25);
        assert!(text.contains("acme, 28 days"), "{text}");
        assert!(
            text.contains("| app | $280.00 | 56% | 0% | 28% | 11% | 5% | 10% | $70.00 | $88 |"),
            "{text}"
        );
        let commands: Vec<&str> = text
            .lines()
            .filter(|line| line.starts_with("agency team-plan"))
            .collect();
        assert_eq!(
            commands,
            ["agency team-plan --org acme --plan app=56/0/28/11/5/88 --plan web=50/50/0/0/0/7"],
            "one command for every team that has a plan, so one signature"
        );
        assert!(text.contains("one version with one signature"), "{text}");
        assert!(
            text.contains("| quiet | $12.00 | - | - | - | - | - | 100% |"),
            "{text}"
        );
        assert!(
            !text.contains("quiet="),
            "a team with no split is not in it"
        );
        assert!(text.contains("quiet: no cost was classified"), "{text}");
        assert!(text.contains("far: not measured: no ?numbers"), "{text}");
    }

    #[test]
    fn a_plan_is_written_and_read_back_as_the_command_writes_it() {
        let (team, plan) = parse_plan("app=56/0/28/11/5/88").unwrap();
        assert_eq!(team, Id::parse("app").unwrap());
        assert_eq!(plan.allocation.new_feature, 56);
        assert_eq!(plan.allocation.incident, 5);
        assert_eq!(plan.weekly_budget_usd, 88);
        assert_eq!(
            plans_command("acme", &[(team, plan)]),
            "agency team-plan --org acme --plan app=56/0/28/11/5/88"
        );
        for bad in [
            "app",
            "app=1/2/3",
            "app=1/2/3/4/5/6/7",
            "app=a/0/0/0/0/0",
            "App Z=1/1/1/1/1/1",
            "=1/2/3/4/5/6",
            "app=-1/0/0/0/0/0",
        ] {
            assert!(parse_plan(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_json_has_each_teams_plan_and_leaves_it_out_when_there_is_no_split() {
        let one = effort(
            28,
            vec![
                team("app", [140.0, 0.0, 70.0, 28.0, 14.0, 28.0]),
                team("quiet", [0.0, 0.0, 0.0, 0.0, 0.0, 12.0]),
            ],
        );
        let plans = suggested_plans(&Id::parse("acme").unwrap(), &one, 25);
        let said = serde_json::to_value(&plans).unwrap();
        assert_eq!(said["org"], "acme");
        assert_eq!(said["teams"][0]["plan"]["weeklyBudgetUsd"], 88);
        assert_eq!(said["teams"][0]["plan"]["allocation"]["newFeature"], 56);
        assert!(said["teams"][1].get("plan").is_none(), "{said}");
        let back: SuggestedPlans = serde_json::from_value(said).unwrap();
        assert_eq!(
            back, plans,
            "what team-plan --from reads is what this prints"
        );
    }
}
