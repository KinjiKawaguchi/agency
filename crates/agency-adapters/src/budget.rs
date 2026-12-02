//! A team's weekly budget status, read from the usage of the teams that have a plan. The Client API
//! and the command line call the same function, so they cannot differ in the week or the thresholds.
use agency_core::budget::{definition_for_budget, status, today, week_spend, week_start};
use agency_core::effort::org_effort;
use agency_core::error::Result;
use agency_core::node::Node;
use agency_core::progress_plan::{add_plans, definition_for_plans};
use agency_core::unit_budgets::{definition_for_unit_budgets, unit_budgets};
use agency_core::usage::team_usage;
use agency_proto::budget::BudgetStatus;
use agency_proto::progress::OrgProgress;
use agency_proto::unit_budgets::UnitBudgets;
use agency_proto::Date;
use agency_proto::Id;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

/// The longest the usage of one team is waited for. A team whose usage does not come in time is
/// reported as `partial`, so that one slow node does not stop the answer for the others.
const MOST_WAIT_PER_TEAM: Duration = Duration::from_secs(8);

/// The spend of each of `teams` from `start` through `today`, read together, each with its own wait. A team whose
/// usage cannot be read, or not in time, is `None`: never counted as zero.
async fn week_spends(
    node: &Node,
    org: &Id,
    teams: BTreeSet<Id>,
    start: &Date,
    today: &Date,
) -> BTreeMap<Id, Option<f64>> {
    let reads = teams.into_iter().map(|id| async move {
        let usage =
            tokio::time::timeout(MOST_WAIT_PER_TEAM, team_usage(node, org, &id, Some(7))).await;
        let spend = usage
            .ok()
            .and_then(|answer| answer.ok())
            .map(|usage| week_spend(&usage, start, today));
        (id, spend)
    });
    futures_util::future::join_all(reads)
        .await
        .into_iter()
        .collect()
}

/// Puts each team's plan, its cost by work type and measured split, and this week's spend against its budget into
/// `progress` (see `add_plans`). The effort is read for the same days, and a team whose effort or usage cannot be
/// had is left without those numbers, and named with the reason when it is the effort.
pub async fn plan_progress(node: &Node, org: &Id, progress: &mut OrgProgress) -> Result<()> {
    let definition = definition_for_plans(node, org)?;
    let (now, offset) = (node.now(), node.utc_offset());
    let (start, today) = (week_start(now, offset), today(now, offset));
    let teams: BTreeSet<Id> = definition.teams().map(|place| place.id).collect();
    let (effort, spends) = tokio::join!(
        org_effort(node, org, Some(progress.days)),
        week_spends(node, org, teams, &start, &today)
    );
    let effort = effort?;
    add_plans(progress, &definition, &effort, &start, &spends);
    Ok(())
}

/// The budget status of `team` for the current week of the node's time zone: the team's own spend and
/// the org's, which is that of the teams that have a plan. A team whose usage cannot be read makes the
/// answer `partial` and is never counted as zero spent.
pub async fn budget_status(node: &Node, org: &Id, team: &Id) -> Result<BudgetStatus> {
    let definition = definition_for_budget(node, org, team)?;
    let (now, offset) = (node.now(), node.utc_offset());
    let (start, today) = (week_start(now, offset), today(now, offset));
    let mut teams: BTreeSet<Id> = definition
        .teams()
        .filter(|place| place.plan.is_some())
        .map(|place| place.id.clone())
        .collect();
    teams.insert(team.clone());
    let spends = week_spends(node, org, teams, &start, &today).await;
    Ok(status(&definition, start, team, &spends)
        .expect("the team was found in the definition just read"))
}

/// How this week's spend stands against the budget of every unit and of the org, for the week of the node's time zone.
/// Every team's usage is read together, each with its own wait: a team whose usage cannot be read makes the units above
/// it `partial`, and is never counted as zero.
pub async fn unit_budget_status(node: &Node, org: &Id) -> Result<UnitBudgets> {
    let definition = definition_for_unit_budgets(node, org)?;
    let (now, offset) = (node.now(), node.utc_offset());
    let (start, today) = (week_start(now, offset), today(now, offset));
    let teams: BTreeSet<Id> = definition.teams().map(|place| place.id).collect();
    let spends = week_spends(node, org, teams, &start, &today).await;
    let generated_at = agency_proto::Timestamp::parse(&node.now_text())
        .expect("the node's clock is a valid protocol time");
    Ok(unit_budgets(&definition, start, generated_at, &spends))
}
