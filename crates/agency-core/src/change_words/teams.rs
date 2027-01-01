//! Departments and teams, in words: each thing of one that changed in a line of its own, who heads them, where a team runs,
//! and the weekly budget a unit carries.
use super::entries::{Entry, List};
use super::places::{node_name, node_outcome, put_in};
use super::plans::plan_lines;
use super::says::Says;
use super::{added, change, changed, removed, Change};
use agency_proto::history::{ChangeOutcome, ChangeSubject};
use agency_proto::org::{Department, TeamPlace};
use agency_proto::{Id, OrgDefinition};

/// The kind of a change to a team, or to who heads a unit: never only counted.
pub(super) const TEAM: &str = "team";

pub(super) fn department_and_team_changes(
    before: &OrgDefinition,
    after: &OrgDefinition,
    changes: &mut Vec<Change>,
) {
    let both = [before, after];
    let departments = List {
        kind: "department",
        about: ChangeSubject::Department,
        id_of: |one: &Department| &one.id,
        label_of: |one: &Department| &one.label,
    };
    departments.compare(
        &before.groups().collect::<Vec<_>>(),
        &after.groups().collect::<Vec<_>>(),
        |fields, one| put_in(fields, after, one.parent.as_ref()),
        |entry, was, now| department_lines(entry, both, was, now),
        changes,
    );
    let teams = List {
        kind: TEAM,
        about: ChangeSubject::Team,
        id_of: |one: &TeamPlace| &one.id,
        label_of: |one: &TeamPlace| &one.label,
    };
    teams.compare(
        &before.teams().collect::<Vec<_>>(),
        &after.teams().collect::<Vec<_>>(),
        |fields, one| put_in(fields, after, one.department.as_ref()),
        |entry, was, now| team_lines(entry, both, was, now),
        changes,
    );
    team_node_changes(before, after, changes);
}

fn department_lines(
    entry: &Entry,
    both: [&OrgDefinition; 2],
    was: &Department,
    now: &Department,
) -> Vec<Change> {
    let mut said = was.clone();
    said.label = now.label.clone();
    said.parent = now.parent.clone();
    said.head = now.head.clone();
    let headed = (was.head != now.head).then(|| {
        let fields = changed(ChangeSubject::Department)
            .with_id(&now.id)
            .with_name(&now.label);
        let words = format!(
            "make {} the head of department {}",
            named(&now.head),
            now.id
        );
        change(TEAM, fields, Says::head(both[1], now.head.as_ref()), words)
    });
    [
        entry.moved(both, was.parent.as_ref(), now.parent.as_ref()),
        headed,
        entry.renamed(&was.label, &now.label),
        (&said != now).then(|| entry.changed_otherwise()),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The lines of a team but where it runs, which `team_node_changes` says.
fn team_lines(
    entry: &Entry,
    both: [&OrgDefinition; 2],
    was: &TeamPlace,
    now: &TeamPlace,
) -> Vec<Change> {
    let (unit, old_unit) = (now.department.as_ref(), was.department.as_ref());
    let mut lines: Vec<Change> = entry.moved(both, old_unit, unit).into_iter().collect();
    lines.extend(plan_lines(
        entry,
        both,
        was.plan.as_ref(),
        now.plan.as_ref(),
    ));
    lines.extend(entry.renamed(&was.label, &now.label));
    if !is_said(was, now) {
        lines.push(entry.changed_otherwise());
    }
    lines
}

/// Whether the lines of a team say all that differs: of its plan, its aims in another order are left.
fn is_said(was: &TeamPlace, now: &TeamPlace) -> bool {
    let mut said = was.clone();
    said.label = now.label.clone();
    said.department = now.department.clone();
    said.node = now.node.clone();
    said.plan = match (was.plan.clone(), now.plan.clone()) {
        (Some(mut old), Some(new)) => {
            old.allocation = new.allocation;
            old.weekly_budget_usd = new.weekly_budget_usd;
            let is_same_set = old.aims.len() == new.aims.len()
                && old.aims.iter().all(|aim| new.aims.contains(aim));
            if !is_same_set {
                old.aims = new.aims;
            }
            Some(old)
        }
        (_, new) => new,
    };
    &said == now
}

/// Where a team goes: the node it moves to, and the node of a team that is added, which the words of a team's change do
/// not say. A node is where the org's work runs, so a version that places a team on another one says so in its own line.
fn team_node_changes(before: &OrgDefinition, after: &OrgDefinition, changes: &mut Vec<Change>) {
    let was: Vec<_> = before.teams().collect();
    for team in after.teams() {
        let id = &team.id;
        let of = || {
            changed(ChangeSubject::Team)
                .with_id(id)
                .with_name(&team.label)
        };
        match was.iter().find(|old| old.id == team.id) {
            Some(old) if old.node != team.node => changes.push(change(
                TEAM,
                of(),
                node_outcome(before, after, &team.node),
                format!("move team {id} to the node {}", team.node),
            )),
            None => changes.push(change(
                TEAM,
                of().with_place(node_name(before, after, &team.node)),
                Says::InFields,
                format!("place team {id} on the node {}", team.node),
            )),
            Some(_) => {}
        }
    }
}

/// The weekly budget a unit carries of its own (`weeklyBudgetUsd`): set, changed or taken away. The budget of a team's
/// plan is said with the plan.
pub(super) fn budget_changes(
    before: &OrgDefinition,
    after: &OrgDefinition,
    changes: &mut Vec<Change>,
) {
    let own = |definition: &OrgDefinition, id: &Id| {
        definition
            .units()
            .find(|unit| &unit.id == id)
            .and_then(|unit| unit.weekly_budget_usd)
    };
    for unit in after.units() {
        let (old, new) = (own(before, &unit.id), unit.weekly_budget_usd);
        let id = &unit.id;
        let about = ChangeSubject::WeeklyBudget;
        let usd = ChangeOutcome::WeeklyBudgetUsd;
        let (fields, says, words) = match (old, new) {
            (old, new) if old == new => continue,
            (None, Some(now)) => (
                added(about),
                Says::Value(usd(now)),
                format!("set a weekly budget of {now} USD for unit {id}"),
            ),
            (Some(was), Some(now)) => (
                changed(about).with_was(usd(was)),
                Says::Value(usd(now)),
                format!("change the weekly budget of unit {id} from {was} to {now} USD"),
            ),
            (_, None) => (
                removed(about),
                Says::InFields,
                format!("clear the weekly budget of unit {id}"),
            ),
        };
        let fields = fields.with_id(id).with_name(&unit.label);
        changes.push(change("weekly budget", fields, says, words));
    }
}

fn named(head: &Option<Id>) -> &str {
    head.as_ref().map_or("no one", Id::as_str)
}

/// Who heads a team, and the org: a team's head is the unit's, in a definition written in units.
pub(super) fn head_changes(
    before: &OrgDefinition,
    after: &OrgDefinition,
    changes: &mut Vec<Change>,
) {
    for unit in after.units().filter(|unit| unit.team.is_some()) {
        let has_another_head = before
            .units()
            .any(|old| old.id == unit.id && old.head != unit.head);
        if has_another_head {
            let words = format!("make {} the head of team {}", named(&unit.head), unit.id);
            let fields = changed(ChangeSubject::Team)
                .with_id(&unit.id)
                .with_name(&unit.label);
            let says = Says::head(after, unit.head.as_ref());
            changes.push(change(TEAM, fields, says, words));
        }
    }
    if before.head() != after.head() {
        let head = after.head().cloned();
        changes.push(change(
            "org",
            changed(ChangeSubject::Org).with_name(&after.label),
            Says::head(after, head.as_ref()),
            format!("make {} the org's head", named(&head)),
        ));
    }
}
