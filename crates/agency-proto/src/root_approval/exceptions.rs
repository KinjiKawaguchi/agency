//! What a draft would do by a move, a list or a name that the custody table refuses (docs/browser-approval.md, "Changes
//! that would do by a move what the table refuses"): each of the seven needs the hardware, whatever else the draft
//! changes.
use super::past::OrgPast;
use crate::agent_unit_keys::{labels::is_label_ok, placement::teams_out_of_their_proof};
use crate::ids::Id;
use crate::org::{Custody, OrgDefinition};
use std::collections::HashSet;

/// Whether one of the seven exceptions holds.
pub(super) fn is_any(newest: &OrgDefinition, draft: &OrgDefinition, past: &OrgPast) -> bool {
    if !newest.is_in_units() || !draft.is_in_units() {
        return false;
    }
    does_a_delegation_reach_more(newest, draft)
        || does_a_browser_write_to_more(newest, draft)
        || teams_out_of_their_proof(newest, draft).next().is_some()
        || is_a_budget_avoided(newest, draft)
        || does_a_holder_come_into_a_team(newest, draft)
        || does_a_name_pass_for_anothers(newest, draft)
        || is_an_awaited_seat_renamed(newest, draft, past)
}

/// The units above a place in `unit`: that unit, and the ones it is in. Each once, so a cycle ends the walk.
fn units_from(body: &OrgDefinition, unit: Option<&Id>) -> HashSet<Id> {
    let mut above = HashSet::new();
    let mut at = unit.cloned();
    while let Some(id) = at {
        at = body
            .units
            .iter()
            .find(|one| one.id == id)
            .and_then(|one| one.parent.clone());
        if !above.insert(id) {
            break;
        }
    }
    above
}

/// For each unit and agent that both versions have, the units above it before and after.
fn places<'a>(
    newest: &'a OrgDefinition,
    draft: &'a OrgDefinition,
) -> impl Iterator<Item = (HashSet<Id>, HashSet<Id>)> + 'a {
    let units = newest.units.iter().filter_map(|unit| {
        let after = draft.units.iter().find(|one| one.id == unit.id)?;
        Some((unit.parent.as_ref(), after.parent.as_ref()))
    });
    let agents = newest.agents.iter().filter_map(|agent| {
        let after = draft.agents.iter().find(|one| one.id == agent.id)?;
        Some((agent.unit.as_ref(), after.unit.as_ref()))
    });
    units
        .chain(agents)
        .map(|(before, after)| (units_from(newest, before), units_from(draft, after)))
}

fn does_a_delegation_reach_more(newest: &OrgDefinition, draft: &OrgDefinition) -> bool {
    let people = draft.root.delegations.iter().map(|one| &one.unit);
    let agents = draft.root.agent_delegations.iter().map(|one| &one.unit);
    let delegated: HashSet<&Id> = people.chain(agents).collect();
    places(newest, draft).any(|(before, after)| {
        after
            .iter()
            .any(|unit| delegated.contains(unit) && !before.contains(unit))
    })
}

fn does_a_browser_write_to_more(newest: &OrgDefinition, draft: &OrgDefinition) -> bool {
    let is_open_to_browsers = |team: &Id| {
        draft
            .talk_custody(team)
            .is_some_and(|custody| custody.contains(&Custody::Browser))
    };
    let had = participants(newest);
    let teams: HashSet<Id> = newest.teams().map(|team| team.id).collect();
    participants(draft)
        .iter()
        .any(|one| teams.contains(one.0) && is_open_to_browsers(one.0) && !had.contains(one))
}

/// Each participant of each team: the team, the name, and the id it stands for.
fn participants(body: &OrgDefinition) -> HashSet<(&Id, &Id, &Id)> {
    body.units
        .iter()
        .flat_map(|unit| {
            let named = unit.team.iter().flat_map(|team| &team.participants);
            named.map(move |(name, id)| (&unit.id, name, id))
        })
        .collect()
}

fn is_a_budget_avoided(newest: &OrgDefinition, draft: &OrgDefinition) -> bool {
    let budgeted: HashSet<&Id> = newest
        .units
        .iter()
        .map(|unit| &unit.id)
        .filter(|unit| newest.unit_budget(unit).is_some())
        .collect();
    let is_removed = |unit: &Id| !draft.units.iter().any(|one| &one.id == unit);
    budgeted.iter().any(|unit| is_removed(unit))
        || places(newest, draft).any(|(before, after)| {
            before
                .iter()
                .any(|unit| budgeted.contains(unit) && !after.contains(unit))
        })
}

fn does_a_holder_come_into_a_team(newest: &OrgDefinition, draft: &OrgDefinition) -> bool {
    let (had, has) = (participants(newest), participants(draft));
    draft.root.agent_delegations.iter().any(|delegation| {
        let holder = &delegation.agent;
        let before = teams_of(newest, holder);
        teams_of(draft, holder)
            .iter()
            .any(|team| !before.contains(team))
            || has.iter().any(|one| one.2 == holder && !had.contains(one))
    })
}

/// The teams `agent` is in: those whose unit is its unit or above it, and those whose participants name it.
fn teams_of(body: &OrgDefinition, agent: &Id) -> HashSet<Id> {
    let unit = body
        .agents
        .iter()
        .find(|one| &one.id == agent)
        .and_then(|one| one.unit.as_ref());
    let above = units_from(body, unit);
    let names =
        |team: &crate::org_units::UnitTeam| team.participants.values().any(|id| id == agent);
    body.units
        .iter()
        .filter(|one| {
            one.team
                .as_ref()
                .is_some_and(|team| above.contains(&one.id) || names(team))
        })
        .map(|one| one.id.clone())
        .collect()
}

/// Whether a label that the draft writes on a seat or an agent, or the id of one it adds, is another's or a reserved word.
fn does_a_name_pass_for_anothers(newest: &OrgDefinition, draft: &OrgDefinition) -> bool {
    let had: Vec<(&Id, &str)> = named(newest).collect();
    let is_ok = |id: &Id, name: &str| is_label_ok(draft, id, name);
    let is_named_wrongly = |(id, label): (&Id, &str)| match had.iter().find(|one| one.0 == id) {
        Some((_, before)) if *before == label => false,
        Some(_) => !is_ok(id, label),
        None => !is_ok(id, label) || !is_ok(id, id.as_str()),
    };
    named(draft).any(is_named_wrongly)
}

/// The seats and the agents, by id and label.
fn named(body: &OrgDefinition) -> impl Iterator<Item = (&Id, &str)> {
    let seats = body.seats.iter().map(|one| (&one.id, one.label.as_str()));
    let agents = body.agents.iter().map(|one| (&one.id, one.label.as_str()));
    seats.chain(agents)
}

fn is_an_awaited_seat_renamed(
    newest: &OrgDefinition,
    draft: &OrgDefinition,
    past: &OrgPast,
) -> bool {
    newest.seats.iter().any(|seat| {
        let after = draft.seats.iter().find(|one| one.id == seat.id);
        past.is_awaited(&seat.id) && after.is_some_and(|after| after.label != seat.label)
    })
}
