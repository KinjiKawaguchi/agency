//! A cost that is not known is not a cost of 0, whatever the pull requests and the costs are (agency#3493).
//!
//! Proved, over generated pull requests (feat, fix, docs, reverts, at any hour of the period) and generated costs:
//!
//! - **Usage not reported gives no cost anywhere**: the summary's cost per merged pull request, each day's `costUsd`, each
//!   day's cost per merged pull request (`day_numbers`) and the cost per item of the development numbers are all absent.
//! - **Usage reported gives a number wherever something was merged**, 0 included: a known cost of 0 is 0.
//! - **The team says which it is**: `usageKnown` is true exactly when usage is reported, whatever was merged.
//! - **Knowing changes nothing else**: the evaluation of a team with usage reported and no cost listed is the evaluation
//!   of a team with none reported, but for those cost fields and `usageKnown`.
//!
//! Assumed: the period and the days are the evaluation's own (`Period`); the facts are the ones given.
use super::*;
use crate::delivery::{day_numbers, development_numbers};
use proptest::prelude::*;

const TITLES: [&str; 4] = [
    "feat(web): a screen",
    "fix(node): a crash",
    "docs: a note",
    "Revert \"feat(web): a screen\"",
];

/// A pull request merged `hours_ago` hours before the evaluation's now (inside its 7 days).
fn merged_hours_ago(title: usize, hours_ago: i64) -> MergedPullRequest {
    let merged = at("2026-11-24T12:00:00Z") - clock::Duration::hours(hours_ago);
    let opened = merged - clock::Duration::hours(2);
    MergedPullRequest {
        opened_at: opened,
        merged_at: merged,
        ..pull_request(
            TITLES[title],
            "",
            "2026-11-20T00:00:00Z",
            "2026-11-21T00:00:00Z",
            None,
            false,
            None,
        )
    }
}

fn input<'a>(
    pull_requests: &'a [MergedPullRequest],
    cost_by_day: Option<&'a [(Date, f64)]>,
) -> Input<'a> {
    Input {
        now: at("2026-11-24T12:00:00Z"),
        offset: UtcOffset::UTC,
        days: 7,
        pull_requests,
        runs: &[],
        cost_by_day,
    }
}

fn pull_requests() -> impl Strategy<Value = Vec<MergedPullRequest>> {
    proptest::collection::vec((0usize..TITLES.len(), 0i64..(6 * 24)), 0..12).prop_map(|found| {
        found
            .into_iter()
            .map(|(title, hours)| merged_hours_ago(title, hours))
            .collect()
    })
}

/// The costs of some of the 7 days, each a whole number of cents, 0 often among them.
fn costs() -> impl Strategy<Value = Vec<(Date, f64)>> {
    proptest::collection::vec((18u32..=24, prop_oneof![Just(0u32), 0u32..100_000]), 0..8).prop_map(
        |found| {
            found
                .into_iter()
                .map(|(day, cents)| (date(&format!("2026-11-{day}")), f64::from(cents) / 100.0))
                .collect()
        },
    )
}

fn merged_total(summary: &agency_proto::evaluation::EvaluationSummary) -> u32 {
    let merged = summary.merged;
    merged.feat
        + merged.fix
        + merged.refactor
        + merged.docs
        + merged.test
        + merged.chore
        + merged.other
        + summary.reverts
}

fn without_costs(mut evaluation: TeamEvaluation) -> TeamEvaluation {
    evaluation.summary.cost_per_merged_pr_usd = None;
    evaluation.is_usage_known = false;
    for day in &mut evaluation.by_day {
        day.cost_usd = None;
    }
    evaluation
}

proptest! {
    #[test]
    fn usage_not_reported_gives_no_cost_anywhere(found in pull_requests()) {
        let unknown = input(&found, None);
        let evaluation = evaluate(team(), &unknown);
        prop_assert_eq!(evaluation.summary.cost_per_merged_pr_usd, None);
        prop_assert!(!evaluation.is_usage_known, "the team says its usage is not known");
        prop_assert!(evaluation.by_day.iter().all(|day| day.cost_usd.is_none()));
        prop_assert!(day_numbers(&unknown).iter().all(|day| day.cost_per_merged_pr_usd.is_none()));
        prop_assert_eq!(development_numbers(&unknown).cost_per_item_usd, None);
    }

    #[test]
    fn usage_reported_gives_a_cost_wherever_something_was_merged(found in pull_requests(), listed in costs()) {
        let known = input(&found, Some(&listed));
        let evaluation = evaluate(team(), &known);
        prop_assert!(evaluation.is_usage_known, "the team says its usage is known, also when it spent nothing");
        prop_assert_eq!(evaluation.summary.cost_per_merged_pr_usd.is_some(), merged_total(&evaluation.summary) > 0);
        prop_assert!(evaluation.by_day.iter().all(|day| day.cost_usd.is_some()));
        let merged_on = |day: &agency_proto::evaluation::DayEvaluation| {
            day.merged.feat + day.merged.fix + day.merged.docs + day.merged.refactor + day.merged.test + day.merged.chore + day.merged.other + day.reverts
        };
        for number in day_numbers(&known) {
            let merged = evaluation.by_day.iter().find(|day| day.date == number.date).map_or(0, merged_on);
            prop_assert_eq!(number.cost_per_merged_pr_usd.is_some(), merged > 0);
        }
        prop_assert_eq!(development_numbers(&known).cost_per_item_usd.is_some(), merged_total(&evaluation.summary) > 0);
    }

    #[test]
    fn knowing_the_usage_changes_nothing_but_the_costs(found in pull_requests()) {
        let none_listed: [(Date, f64); 0] = [];
        let known = evaluate(team(), &input(&found, Some(&none_listed)));
        let unknown = evaluate(team(), &input(&found, None));
        prop_assert_eq!(without_costs(known), unknown);
    }
}

#[test]
fn a_known_cost_of_zero_is_zero_and_an_unknown_cost_is_not() {
    let found = [merged_hours_ago(0, 5), merged_hours_ago(1, 6)];
    let zero = [(date("2026-11-24"), 0.0)];
    let known = evaluate(team(), &input(&found, Some(&zero)));
    assert_eq!(known.summary.cost_per_merged_pr_usd, Some(0.0));
    assert_eq!(known.by_day[0].cost_usd, Some(0.0));
    let unknown = evaluate(team(), &input(&found, None));
    assert_eq!(unknown.summary.cost_per_merged_pr_usd, None);
    assert_eq!(unknown.by_day[0].cost_usd, None);
}

#[test]
fn the_development_numbers_of_a_team_with_no_usage_say_no_cost_over_two_merges() {
    let found = [merged_hours_ago(0, 5), merged_hours_ago(1, 6)];
    let unknown = development_numbers(&input(&found, None));
    assert_eq!((unknown.merges, unknown.cost_per_item_usd), (2, None));
    let known = development_numbers(&input(&found, Some(&[])));
    assert_eq!((known.merges, known.cost_per_item_usd), (2, Some(0.0)));
}
