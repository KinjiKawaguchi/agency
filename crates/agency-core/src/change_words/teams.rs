//! Departments and teams, in words: each thing of one that changed in a line of its own, who heads them, where a team runs,
//! and the weekly budget a unit carries.
use super::entries::{Entry, List};
use super::places::{node_name, node_outcome, put_in};
use super::plans::plan_lines;
use super::says::Says;
use super::{added, change, changed, removed, Change};
use agency_proto::history::{ChangeKind, ChangeOutcome, ChangeStep, ChangeSubject};
use agency_proto::org::{Department, TeamPlace, TeamPlan};
use agency_proto::org_model::Unit;
use agency_proto::{Id, OrgDefinition};

/// The kind of a change to a team, or to who heads a unit: never only counted.
pub(super) const TEAM: &str = "team";

pub(super) fn department_and_team_changes(
    before: &OrgDefinition,
    after: &OrgDefinition,
    changes: &mut Vec<Change>,
) {
    let both = [before, after];
    let units = both.map(|one| one.units().collect::<Vec<_>>());
    let mut lines = vec![];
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
        |_, one| match turned(&units, &one.id) {
            Some(_) => vec![],
            None => headed(after, (&one.id, &one.label), None, one.head.as_ref())
                .into_iter()
                .collect(),
        },
        |entry, was, now| department_lines(entry, both, was, now),
        &mut lines,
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
        |entry, one| match turned(&units, &one.id) {
            Some(_) => vec![],
            None => plan_lines(entry, both, None, one.plan.as_ref()),
        },
        |entry, was, now| team_lines(entry, both, was, now),
        &mut lines,
    );
    changes.extend(
        lines
            .into_iter()
            .map(|line| with_its_other_side(&units, line)),
    );
    turned_unit_changes(both, &units, changes);
    team_node_changes(before, after, changes);
}

/// The lines of each unit that became a team or stopped being one. It is said as one that goes and one that comes, which
/// say nothing of what it was: so the unit it is in, its head, its plan and its name have lines of their own, as of a unit
/// that stays what it is. `head_changes` says who heads one that is a team now.
fn turned_unit_changes(
    both: [&OrgDefinition; 2],
    units: &[Vec<Unit>; 2],
    changes: &mut Vec<Change>,
) {
    for (was, now) in units[1].iter().filter_map(|one| turned(units, &one.id)) {
        let team = Entry::listed(TEAM, ChangeSubject::Team, &now.id, &now.label);
        let department =
            Entry::listed("department", ChangeSubject::Department, &now.id, &now.label);
        let entry = if now.team.is_some() {
            &team
        } else {
            let (old, new) = (was.head.as_ref(), now.head.as_ref());
            changes.extend(headed(both[1], (&now.id, &now.label), old, new));
            &department
        };
        changes.extend(entry.moved(both, was.parent.as_ref(), now.parent.as_ref()));
        // A plan is a team's, before or after.
        let [old, new] = both.map(|one| plan_of(one, &now.id));
        changes.extend(plan_lines(&team, both, old.as_ref(), new.as_ref()));
        changes.extend(entry.renamed(&was.label, &now.label));
    }
}

/// `line`, and of one that adds or removes a unit which only became a team or stopped being one, what the unit is on the
/// other side: it stays, and neither line reads as one that comes or goes.
fn with_its_other_side(units: &[Vec<Unit>; 2], line: Change) -> Change {
    let id = line.fields.id.as_deref().and_then(|id| Id::parse(id).ok());
    if id.and_then(|id| turned(units, &id)).is_none() {
        return line;
    }
    let other = match line.fields.about {
        ChangeSubject::Team => "department",
        _ => TEAM,
    };
    let side = match line.fields.kind {
        ChangeKind::Added => format!("which was a {other}"),
        ChangeKind::Removed => format!("which is a {other} now"),
        ChangeKind::Changed => return line,
    };
    let words = format!("{}, {side}", line.words);
    change(
        line.kind,
        line.fields,
        Says::step(ChangeStep::UnitTurned),
        words,
    )
}

/// The unit `id` as it was and as it is, where it is a team in one of the two versions only.
fn turned<'a>([before, after]: &'a [Vec<Unit>; 2], id: &Id) -> Option<(&'a Unit, &'a Unit)> {
    let (was, now) = (only(before, id)?, only(after, id)?);
    (was.team.is_some() != now.team.is_some()).then_some((was, now))
}

/// The unit `id` of `units`, where one has that id: a department and a team may share one in a definition not written in
/// units, and neither became the other then.
fn only<'a>(units: &'a [Unit], id: &Id) -> Option<&'a Unit> {
    let mut found = units.iter().filter(|one| &one.id == id);
    found.next().filter(|_| found.next().is_none())
}

/// The plan of unit `id` as the definition writes it, also where it writes one for a unit that is no team.
fn plan_of(definition: &OrgDefinition, id: &Id) -> Option<TeamPlan> {
    match definition.written_unit(id) {
        Some(unit) => unit.plan.clone(),
        None => definition.team(id).and_then(|team| team.plan),
    }
}

/// Who heads the department `id` now, where that is another one.
fn headed(
    after: &OrgDefinition,
    (id, label): (&Id, &str),
    was: Option<&Id>,
    now: Option<&Id>,
) -> Option<Change> {
    (was != now).then(|| {
        let fields = changed(ChangeSubject::Department)
            .with_id(id)
            .with_name(label);
        let words = format!("make {} the head of department {id}", named(now));
        change(TEAM, fields, Says::head(after, now), words)
    })
}

fn department_lines(
    entry: &Entry,
    both: [&OrgDefinition; 2],
    was: &Department,
    now: &Department,
) -> Vec<Change> {
    [
        entry.moved(both, was.parent.as_ref(), now.parent.as_ref()),
        headed(
            both[1],
            (&now.id, &now.label),
            was.head.as_ref(),
            now.head.as_ref(),
        ),
        entry.renamed(&was.label, &now.label),
        entry.beside(&["parent", "head", "label"], was, now),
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
                Says::step(ChangeStep::Placed),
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

fn named(head: Option<&Id>) -> &str {
    head.map_or("no one", Id::as_str)
}

/// Who heads a team, and the org: a team's head is the unit's, in a definition written in units.
pub(super) fn head_changes(
    before: &OrgDefinition,
    after: &OrgDefinition,
    changes: &mut Vec<Change>,
) {
    let units_before: Vec<Unit> = before.units().collect();
    for unit in after.units().filter(|unit| unit.team.is_some()) {
        // A team has a head only in a definition written in units, where no two share an id.
        let old = only(&units_before, &unit.id).and_then(|old| old.head.as_ref());
        if old != unit.head.as_ref() {
            let words = format!(
                "make {} the head of team {}",
                named(unit.head.as_ref()),
                unit.id
            );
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
            format!("make {} the org's head", named(head.as_ref())),
        ));
    }
}
