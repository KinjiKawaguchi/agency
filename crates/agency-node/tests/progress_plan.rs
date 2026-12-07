//! The plan, the cost by work type, the measured split and this week's spend of each team, in the progress.
mod common;

use agency_core::delivery::MergedPullRequest;
use agency_core::departments::plan_team;
use agency_proto::org::{Allocation, TeamPlan};
use agency_proto::progress::OrgProgress;
use common::evaluation::{at, configure, facts};
use common::{alice, id, Running};
use reqwest::Client;

const USAGE: &str = include_str!("../../../testdata/tokenusage.sample.json");

async fn progress(running: &Running) -> OrgProgress {
    let response = Client::new()
        .get(format!("{}/api/orgs/acme/progress", running.url()))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 200);
    response.json().await.unwrap()
}

fn plan(weekly_budget_usd: u32) -> TeamPlan {
    TeamPlan::new(
        Allocation {
            new_feature: 60,
            improvement: 10,
            maintenance: 15,
            debt: 10,
            incident: 5,
        },
        weekly_budget_usd,
    )
}

/// The shared facts (a feature merged on the 24th) and a fix merged on the 23rd.
fn with_a_fix() -> agency_core::delivery::DeliveryFacts {
    let mut found = facts();
    let first: MergedPullRequest = found.pull_requests[0].clone();
    found.pull_requests.push(MergedPullRequest {
        number: 100,
        title: "fix(web): a crash".into(),
        merged_at: at("2026-11-23T10:00:00Z"),
        ..first
    });
    found
}

#[tokio::test]
async fn a_team_has_its_plan_its_cost_by_type_its_split_and_its_week_against_the_budget() {
    let (alice, memory) = alice().await;
    configure(&alice);
    alice.delivery.0.lock().unwrap().facts = Some(Ok(with_a_fix()));
    memory.lock().unwrap().usage = Some(serde_json::from_str(USAGE).unwrap());
    plan_team(&alice.node, &id("acme"), &id("app"), Some(plan(15))).unwrap();
    let answer = progress(&alice).await;
    let team = &answer.by_team[0];
    assert_eq!(team.plan, Some(plan(15)));
    // The usage of the sample: 9.55 dollars on the 23rd (a fix merged) and 3.75 on the 24th (a feature merged).
    let costs = team.cost_by_type.unwrap();
    assert_eq!(
        (costs.maintenance, costs.new_feature),
        (9.55, 3.75),
        "{costs:?}"
    );
    assert_eq!(costs.unclassified, 0.0);
    let share = team.share.as_ref().unwrap();
    assert_eq!(
        (share.new_feature, share.maintenance, share.debt),
        (28, 72, 0),
        "3.75 of 13.30 is 28.2 percent, 9.55 is 71.8"
    );
    assert_eq!(share.total(), 100);
    assert_eq!(
        answer.cost_by_type, team.cost_by_type,
        "one team: the org's is the team's"
    );
    // This week (from Monday the 23rd) the team spent 13.30 of 15: past 80 percent.
    assert_eq!(answer.week_start.as_ref().unwrap().as_str(), "2026-11-23");
    assert_eq!(team.week_spend_usd, Some(13.3));
    assert_eq!(
        team.budget_state,
        Some(agency_proto::budget::BudgetState::Warning)
    );
    let budget = answer.budget.as_ref().unwrap();
    assert_eq!(
        (budget.cap_usd, budget.spent_usd, budget.partial),
        (Some(15), 13.3, false)
    );
    assert!(answer.effort_unavailable.is_empty());
}

#[tokio::test]
async fn a_team_with_no_plan_has_none_and_no_state_and_the_org_no_budget() {
    let (alice, memory) = alice().await;
    configure(&alice);
    alice.delivery.0.lock().unwrap().facts = Some(Ok(with_a_fix()));
    memory.lock().unwrap().usage = Some(serde_json::from_str(USAGE).unwrap());
    let answer = progress(&alice).await;
    let team = &answer.by_team[0];
    assert!(team.plan.is_none() && team.budget_state.is_none());
    assert_eq!(
        team.week_spend_usd,
        Some(13.3),
        "the spend is told with no plan too"
    );
    assert!(answer.budget.is_none());
    assert!(
        answer.cost_usd.is_some() && answer.by_day.iter().all(|day| day.cost_usd.is_some()),
        "the team knows its cost, so the org has one: {answer:?}"
    );
    let said = serde_json::to_value(&answer.by_team[0]).unwrap();
    assert!(said.get("plan").is_none() && said.get("budgetState").is_none());
}

#[tokio::test]
async fn a_team_whose_effort_or_usage_is_not_known_is_left_out_of_the_numbers_and_never_zero() {
    let (alice, _) = alice().await;
    configure(&alice);
    // The memory runtime reports no usage, and the facts are there: no token usage, so no effort and no spend.
    alice.delivery.0.lock().unwrap().facts = Some(Ok(facts()));
    plan_team(&alice.node, &id("acme"), &id("app"), Some(plan(15))).unwrap();
    let answer = progress(&alice).await;
    let team = &answer.by_team[0];
    assert!(
        team.cost_by_type.is_none() && team.share.is_none(),
        "{team:?}"
    );
    assert!(
        team.week_spend_usd.is_none() && team.budget_state.is_none(),
        "{team:?}"
    );
    assert!(
        team.cost_usd.is_none(),
        "a team whose usage is not known has no cost, not a cost of 0: {team:?}"
    );
    assert!(
        answer.cost_usd.is_none() && answer.by_day.iter().all(|day| day.cost_usd.is_none()),
        "no team of the org knows its cost, so the org has none, not 0: {answer:?}"
    );
    assert!(answer.cost_by_type.is_none());
    assert_eq!(answer.effort_unavailable.len(), 1);
    assert_eq!(answer.effort_unavailable[0].team, id("app"));
    let budget = answer.budget.as_ref().unwrap();
    assert!(budget.partial, "the planned team's spend is not known");
}
