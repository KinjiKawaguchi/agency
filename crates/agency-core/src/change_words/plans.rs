//! What a team's plan says, in words: its weekly budget, the share of each kind of work, and what its projects aim at.
use super::entries::{quoted, Entry};
use super::says::{kpi_of, Says};
use super::Change;
use agency_proto::history::{ChangeOutcome, ChangeStep, EpicAim};
use agency_proto::org::{Allocation, TeamPlan};
use agency_proto::outcome::Aim;
use agency_proto::OrgDefinition;

/// The lines of a plan that is another one, a first one, or taken away.
pub(super) fn plan_lines(
    entry: &Entry,
    [before, after]: [&OrgDefinition; 2],
    was: Option<&TeamPlan>,
    now: Option<&TeamPlan>,
) -> Vec<Change> {
    let (old, new) = (was.map(aims_of), now.map(aims_of));
    let (old, new) = (old.unwrap_or_default(), new.unwrap_or_default());
    let team = entry.words();
    let mut lines: Vec<Change> = budget_line(entry, was, now).into_iter().collect();
    if let Some(plan) = now.filter(|now| was.map(|was| &was.allocation) != Some(&now.allocation)) {
        let words = format!("plan the work of {team} as {}", shares(&plan.allocation));
        let says = Says::Value(ChangeOutcome::PlannedShares(plan.allocation.clone()));
        lines.push(entry.line(says, words));
    }
    for aim in new.iter().filter(|aim| !old.contains(aim)) {
        let words = format!(
            "aim project {} of {team} at KPI {}",
            quoted(&aim.epic),
            aim.kpi
        );
        let says = Says::Value(ChangeOutcome::Aim(named(after, aim)));
        lines.push(entry.line(says, words));
    }
    for aim in old.iter().filter(|aim| !new.contains(aim)) {
        let epic = quoted(&aim.epic);
        let words = format!(
            "take the aim at KPI {} off project {epic} of {team}",
            aim.kpi
        );
        let says = Says::Value(ChangeOutcome::NoAim(named(before, aim)));
        lines.push(entry.line(says, words));
    }
    lines
}

fn aims_of(plan: &TeamPlan) -> &[Aim] {
    &plan.aims
}

fn named(definition: &OrgDefinition, aim: &Aim) -> EpicAim {
    EpicAim::new(&aim.epic, kpi_of(definition, &aim.kpi))
}

fn budget_line(entry: &Entry, was: Option<&TeamPlan>, now: Option<&TeamPlan>) -> Option<Change> {
    let team = entry.words();
    let usd = ChangeOutcome::PlannedWeeklyBudgetUsd;
    match (was, now) {
        (None, None) => None,
        (None, Some(plan)) => {
            let now = plan.weekly_budget_usd;
            let words = format!("plan a weekly budget of {now} USD for {team}");
            Some(entry.line(Says::Value(usd(now)), words))
        }
        (Some(plan), None) => {
            let was = plan.weekly_budget_usd;
            let words =
                format!("take away the plan of {team}, with its weekly budget of {was} USD");
            Some(entry.value_changed(usd(was), ChangeOutcome::Step(ChangeStep::NoPlan), words))
        }
        (Some(was), Some(now)) => {
            let (was, now) = (was.weekly_budget_usd, now.weekly_budget_usd);
            (was != now).then(|| {
                let words =
                    format!("change the planned weekly budget of {team} from {was} to {now} USD");
                entry.value_changed(usd(was), usd(now), words)
            })
        }
    }
}

fn shares(allocation: &Allocation) -> String {
    let Allocation {
        new_feature,
        improvement,
        maintenance,
        debt,
        incident,
    } = allocation;
    format!(
        "{new_feature}% new features, {improvement}% improvement, {maintenance}% maintenance, {debt}% debt, {incident}% incidents"
    )
}
