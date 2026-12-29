//! What a browser may change of an org's units, teams, agents and seats (docs/browser-approval.md, "The rule"): the rows
//! of its first table. They are taken from the draft into the newest version, field by field, so that whatever the two
//! still differ in is what no row names, and needs the hardware.
use super::past::OrgPast;
use crate::agent_unit_keys::placement::{is_outside_the_org, org_origins};
use crate::ids::Id;
use crate::org::{Custody, OrgDefinition};
use crate::org_units::{Agent, OrgUnit, UnitTeam};
use crate::seat::Seat;
use std::collections::HashSet;

/// `newest` with the browser's rows taken from `draft`, and `draft` without the entries it adds under the rows: equal but
/// for what the rows do not name. `None` when an entry the draft adds is not one a browser adds.
pub(super) fn with_rows(
    newest: &OrgDefinition,
    draft: &OrgDefinition,
    past: &OrgPast,
) -> Option<(OrgDefinition, OrgDefinition)> {
    if !newest.is_in_units() || !draft.is_in_units() {
        return Some((newest.clone(), draft.clone()));
    }
    let origins = org_origins(newest);
    if !are_added_by_the_rows(newest, draft, past, &origins) {
        return None;
    }
    let rows = Rows {
        newest,
        draft,
        past,
        origins: &origins,
    };
    let moved = OrgDefinition {
        units: rows.units(),
        agents: rows.agents(),
        seats: rows.seats(),
        ..newest.clone()
    };
    let (units, agents, seats) = (
        ids(&newest.units, |one| &one.id),
        ids(&newest.agents, |one| &one.id),
        ids(&newest.seats, |one| &one.id),
    );
    let kept = OrgDefinition {
        units: only(&draft.units, |one| units.contains(&one.id)),
        agents: only(&draft.agents, |one| agents.contains(&one.id)),
        seats: only(&draft.seats, |one| seats.contains(&one.id)),
        ..draft.clone()
    };
    Some((moved, kept))
}

/// Whether `draft` adds a unit, an agent or a seat, or gives a unit a team: what the rule judges by the ids that earlier
/// versions had. A caller that has to read those versions reads them only then.
pub fn asks_the_past(newest: &OrgDefinition, draft: &OrgDefinition) -> bool {
    let units = ids(&newest.units, |one| &one.id);
    let agents = ids(&newest.agents, |one| &one.id);
    let seats = ids(&newest.seats, |one| &one.id);
    let has_team = |id: &Id| newest.team(id).is_some();
    draft
        .units
        .iter()
        .any(|one| !units.contains(&one.id) || (one.team.is_some() && !has_team(&one.id)))
        || draft.agents.iter().any(|one| !agents.contains(&one.id))
        || draft.seats.iter().any(|one| !seats.contains(&one.id))
}

fn ids<T>(entries: &[T], id: impl Fn(&T) -> &Id) -> HashSet<&Id> {
    entries.iter().map(id).collect()
}

fn only<T: Clone>(entries: &[T], keeps: impl Fn(&T) -> bool) -> Vec<T> {
    entries.iter().filter(|one| keeps(one)).cloned().collect()
}

/// Whether each unit, agent and seat that `draft` adds has an id no version had, and no field but those a browser writes.
fn are_added_by_the_rows(
    newest: &OrgDefinition,
    draft: &OrgDefinition,
    past: &OrgPast,
    origins: &[String],
) -> bool {
    let past = past.clone().with_version(newest);
    let units = ids(&newest.units, |one| &one.id);
    let agents = ids(&newest.agents, |one| &one.id);
    let seats = ids(&newest.seats, |one| &one.id);
    let mut added_units = draft.units.iter().filter(|one| !units.contains(&one.id));
    let mut added_agents = draft.agents.iter().filter(|one| !agents.contains(&one.id));
    let mut added_seats = draft.seats.iter().filter(|one| !seats.contains(&one.id));
    added_units.all(|unit| past.is_new(&unit.id) && is_plain_unit(unit, origins))
        && added_agents.all(|agent| past.is_new(&agent.id) && is_plain_agent(agent))
        && added_seats.all(|seat| past.is_new(&seat.id) && is_plain_seat(seat))
}

/// Whether an added unit has no field but its id, label, parent and head, what a browser sets on any unit (its targets),
/// and a team that is plain.
fn is_plain_unit(unit: &OrgUnit, origins: &[String]) -> bool {
    let plain = OrgUnit {
        team: unit.team.clone(),
        targets: unit.targets.clone(),
        ..OrgUnit::new(unit.id.clone(), unit.label.clone())
            .with_parent(unit.parent.clone())
            .with_head(unit.head.clone())
    };
    plain == *unit
        && unit
            .team
            .as_ref()
            .is_none_or(|team| is_plain_team(team, origins))
}

/// Whether an added team runs on a node of the org and has no field but that node, its owner and participants, and what a
/// browser sets on any team (that the hardware only writes to its agents).
fn is_plain_team(team: &UnitTeam, origins: &[String]) -> bool {
    let talk = team
        .talk
        .clone()
        .filter(|talk| talk.custody == [Custody::Hardware]);
    let plain = UnitTeam {
        talk,
        owner: team.owner.clone(),
        participants: team.participants.clone(),
        ..bare_team(&team.node)
    };
    plain == *team && !is_outside_the_org(&team.node, origins)
}

/// A team with no field but its node.
fn bare_team(node: &str) -> UnitTeam {
    UnitTeam {
        node: node.to_owned(),
        talk: None,
        owner: None,
        participants: std::collections::BTreeMap::new(),
        practices: None,
        working_settings: std::collections::BTreeMap::new(),
    }
}

/// Whether an added agent has no field but its id, label, unit and job.
fn is_plain_agent(agent: &Agent) -> bool {
    let plain = Agent::new(agent.id.clone(), agent.label.clone(), agent.unit.clone())
        .with_job(agent.job.clone());
    plain == *agent
}

/// Whether an added seat has no field but its id, label and unit.
fn is_plain_seat(seat: &Seat) -> bool {
    Seat::new(seat.id.clone(), seat.label.clone()).placed(seat.unit.clone(), true) == *seat
}

/// The entries both versions have, each as `newest` has it but for what a browser may change of it. An entry a browser may
/// take away is left out when the draft has none of its id.
struct Rows<'a> {
    newest: &'a OrgDefinition,
    draft: &'a OrgDefinition,
    past: &'a OrgPast,
    origins: &'a [String],
}

impl Rows<'_> {
    fn units(&self) -> Vec<OrgUnit> {
        let after = |unit: &OrgUnit| self.draft.units.iter().find(|one| one.id == unit.id);
        self.newest
            .units
            .iter()
            .filter_map(|unit| after(unit).map(|after| self.unit(unit, after)))
            .collect()
    }

    fn unit(&self, before: &OrgUnit, after: &OrgUnit) -> OrgUnit {
        OrgUnit {
            label: after.label.clone(),
            parent: after.parent.clone(),
            head: after.head.clone(),
            team: self.team(before, after),
            ..before.clone()
        }
    }

    /// The team of a unit both versions have. One added to a unit that ran none in any version is taken when it is plain
    /// and names no owner: who decides in a team the org has stays with the hardware.
    fn team(&self, before: &OrgUnit, after: &OrgUnit) -> Option<UnitTeam> {
        match (&before.team, &after.team) {
            (_, None) => None,
            (None, Some(added)) => (self.past.never_ran_a_team(&before.id)
                && added.owner.is_none()
                && is_plain_team(added, self.origins))
            .then(|| added.clone()),
            (Some(team), Some(after)) => Some(self.team_kept(team, after)),
        }
    }

    fn team_kept(&self, before: &UnitTeam, after: &UnitTeam) -> UnitTeam {
        let node = if is_outside_the_org(&after.node, self.origins) {
            &before.node
        } else {
            &after.node
        };
        let participants = if self.only_agents_change(before, after) {
            &after.participants
        } else {
            &before.participants
        };
        UnitTeam {
            node: node.clone(),
            participants: participants.clone(),
            ..before.clone()
        }
    }

    /// Whether every participant that one of the two teams names, and the other does not or for another id, is an agent
    /// in its own version.
    fn only_agents_change(&self, before: &UnitTeam, after: &UnitTeam) -> bool {
        let is_agent =
            |version: &OrgDefinition, id: &Id| version.agents.iter().any(|agent| &agent.id == id);
        let taken_out = before
            .participants
            .iter()
            .filter(|(name, id)| after.participants.get(*name) != Some(*id));
        let put_in = after
            .participants
            .iter()
            .filter(|(name, id)| before.participants.get(*name) != Some(*id));
        taken_out
            .map(|(_, id)| is_agent(self.newest, id))
            .chain(put_in.map(|(_, id)| is_agent(self.draft, id)))
            .all(|is_agent| is_agent)
    }

    fn agents(&self) -> Vec<Agent> {
        let after = |agent: &Agent| self.draft.agents.iter().find(|one| one.id == agent.id);
        self.newest
            .agents
            .iter()
            .filter_map(|agent| {
                after(agent).map(|after| Agent {
                    label: after.label.clone(),
                    unit: after.unit.clone(),
                    job: after.job.clone(),
                    ..agent.clone()
                })
            })
            .collect()
    }

    /// Every seat of the newest version, with the label the draft gives it: no browser takes a seat away.
    fn seats(&self) -> Vec<Seat> {
        let label = |seat: &Seat| {
            let after = self.draft.seats.iter().find(|one| one.id == seat.id);
            after.map_or_else(|| seat.label.clone(), |after| after.label.clone())
        };
        self.newest
            .seats
            .iter()
            .map(|seat| Seat {
                label: label(seat),
                ..seat.clone()
            })
            .collect()
    }
}
