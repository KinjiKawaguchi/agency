//! A plan for each team made from what the node measured: the split of the team's cost by work type over a period, and
//! the weekly budget at the period's average plus a margin (`agency plan-suggest`). It only says what the plan would
//! be; the root signs one with `agency team-plan`.
use agency_proto::effort::Effort;
use agency_proto::org::{printable, MAX_WEEKLY_BUDGET_USD};
use agency_proto::Id;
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
    pub allocation: Option<[u32; 5]>,
    /// The period's cost for a week.
    pub weekly_average_usd: f64,
    /// The average plus the margin, rounded up to whole dollars and held to the most a plan may say.
    pub weekly_budget_usd: u32,
}

/// `costs` as whole percents that add up to 100, by the largest remainder (a tie goes to the earlier type). Nothing
/// when the costs add up to nothing.
fn rounded_split(costs: [f64; 5]) -> Option<[u32; 5]> {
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
    Some(split)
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

/// The suggestions as a table for a person (and for a comment on an issue), then the commands that would sign each
/// plan, then the teams that have no numbers.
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
        let percents = one.allocation.map_or_else(
            || vec!["-".to_owned(); 5],
            |split| split.iter().map(|percent| format!("{percent}%")).collect(),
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
    let signable: Vec<&TeamSuggestion> = suggestions
        .iter()
        .filter(|one| one.allocation.is_some() && one.weekly_budget_usd > 0)
        .collect();
    if !signable.is_empty() {
        let _ = writeln!(out, "\nTo sign (the root's node):");
    }
    for one in signable {
        let split = one.allocation.expect("filtered above");
        let _ = writeln!(
            out,
            "agency team-plan --org {org} --team {} --new-feature {} --improvement {} --maintenance {} --debt {} --incident {} --weekly-budget-usd {}",
            one.team, split[0], split[1], split[2], split[3], split[4], one.weekly_budget_usd
        );
    }
    for one in suggestions
        .iter()
        .filter(|one| one.allocation.is_none() || one.weekly_budget_usd == 0)
    {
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
    fn a_split_is_rounded_to_whole_percents_that_add_up_to_100() {
        assert_eq!(
            rounded_split([60.0, 10.0, 15.0, 10.0, 5.0]),
            Some([60, 10, 15, 10, 5])
        );
        assert_eq!(
            rounded_split([1.0, 1.0, 1.0, 0.0, 0.0]),
            Some([34, 33, 33, 0, 0]),
            "a tie in the remainders goes to the earlier type"
        );
        assert_eq!(
            rounded_split([2.0, 0.0, 0.0, 1.0, 0.0]),
            Some([67, 0, 0, 33, 0])
        );
        let odd = rounded_split([12.34, 56.78, 9.01, 0.5, 21.37]).unwrap();
        assert_eq!(odd.iter().sum::<u32>(), 100);
        assert_eq!(
            odd,
            [12, 57, 9, 1, 21],
            "floors are 12, 56, 9, 0, 21; the two left go to the largest remainders, .78 and .5"
        );
        assert_eq!(rounded_split([0.0; 5]), None, "no cost, no split");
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
        assert_eq!(plan.allocation, Some([50, 0, 50, 0, 0]));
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
    fn the_table_names_each_team_and_the_commands_that_sign_it() {
        let mut one = effort(
            28,
            vec![
                team("app", [140.0, 0.0, 70.0, 28.0, 14.0, 28.0]),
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
        assert!(text.contains(
            "agency team-plan --org acme --team app --new-feature 56 --improvement 0 --maintenance 28 --debt 11 --incident 5 --weekly-budget-usd 88"
        ), "{text}");
        assert!(
            text.contains("| quiet | $12.00 | - | - | - | - | - | 100% |"),
            "{text}"
        );
        assert!(
            !text.contains("--team quiet"),
            "a team with no split has no line to sign"
        );
        assert!(text.contains("quiet: no cost was classified"), "{text}");
        assert!(text.contains("far: not measured: no ?numbers"), "{text}");
    }
}
