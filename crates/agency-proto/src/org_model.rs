//! The org as units, teams and heads, read the same way whatever shape its definition is written in. A unit is a
//! department or a team: units nest by `parent`, a team is a unit a harness runs, and a unit may have a head. Code
//! reads the org's structure through these, never through the definition's lists, so that a definition written
//! another way is read by the same code (agency#674). The lists are private to this crate, so a reader that went
//! around these would not compile.
use crate::org::{Department, OrgDefinition, Person, TeamPlace};
use crate::org_units::{Agent, OrgUnit, UNIT_SHAPE};
use crate::seat::Seat;
use crate::Id;

/// A unit of the org: a department, or a team (`team` is then the team's place).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    pub id: Id,
    pub label: String,
    pub parent: Option<Id>,
    /// Who heads the unit: a person (an agent too, in a definition that has agents).
    pub head: Option<Id>,
    pub team: Option<TeamPlace>,
    /// The unit's own weekly budget (`weeklyBudgetUsd` of a unit with no plan), in whole US dollars. A team with a
    /// plan has its budget in the plan: read the unit's budget through `OrgDefinition::unit_budget`.
    pub weekly_budget_usd: Option<u32>,
}

impl OrgDefinition {
    /// The departments as written, for a test or a fixture that builds a definition written with departments.
    /// Every command writes through `put_group` and `drop_group`, and every reader goes through `groups()`.
    pub fn departments_mut(&mut self) -> &mut Vec<Department> {
        &mut self.departments
    }

    /// The team places as written, for a test or a fixture that builds a definition written with teams. Every
    /// command writes through `put_team` and `drop_team`, and every reader goes through `teams()` or `team()`.
    pub fn teams_mut(&mut self) -> &mut Vec<TeamPlace> {
        &mut self.teams
    }

    /// Whether the definition is written in units (shape 2) rather than with departments and teams.
    pub fn is_in_units(&self) -> bool {
        self.shape == Some(UNIT_SHAPE)
    }

    /// The shape the definition is written in as a number: 1 for departments and teams (a definition that has no
    /// `shape`), 2 for units.
    pub fn shape_number(&self) -> u8 {
        if self.is_in_units() {
            UNIT_SHAPE
        } else {
            1
        }
    }

    /// The org's teams, in the definition's order: each one's id, label, node, the unit it is in
    /// (`department`), and its plan.
    pub fn teams(&self) -> impl Iterator<Item = TeamPlace> + '_ {
        let written = self.teams.iter().cloned();
        let in_units = self.units.iter().filter_map(|unit| {
            let team = unit.team.as_ref()?;
            Some(
                TeamPlace::new(unit.id.clone(), unit.label.clone(), team.node.clone())
                    .with_department(unit.parent.clone())
                    .with_plan(unit.plan.clone()),
            )
        });
        written.chain(in_units)
    }

    pub fn team(&self, id: &Id) -> Option<TeamPlace> {
        self.teams().find(|one| &one.id == id)
    }

    /// The units that are not teams (the departments, in a definition written with them), in the definition's
    /// order.
    pub fn groups(&self) -> impl Iterator<Item = Department> + '_ {
        let written = self.departments.iter().cloned();
        let in_units = self
            .units
            .iter()
            .filter(|unit| unit.team.is_none())
            .map(|unit| Department {
                id: unit.id.clone(),
                label: unit.label.clone(),
                parent: unit.parent.clone(),
                head: unit.head.clone(),
            });
        written.chain(in_units)
    }

    /// A unit that is not a team, by id.
    pub fn group(&self, id: &Id) -> Option<Department> {
        self.groups().find(|one| &one.id == id)
    }

    /// Every unit of the org. A definition with departments lists its departments, then its teams; there a
    /// department and a team may share an id, and a unit's parent is always the department. A definition in units
    /// lists its units as written.
    pub fn units(&self) -> impl Iterator<Item = Unit> + '_ {
        let groups = self.departments.iter().map(|group| Unit {
            id: group.id.clone(),
            label: group.label.clone(),
            parent: group.parent.clone(),
            head: group.head.clone(),
            team: None,
            weekly_budget_usd: None,
        });
        let teams = self.teams.iter().map(|team| Unit {
            id: team.id.clone(),
            label: team.label.clone(),
            parent: team.department.clone(),
            head: None,
            team: Some(team.clone()),
            weekly_budget_usd: None,
        });
        let in_units = self.units.iter().map(|unit| Unit {
            id: unit.id.clone(),
            label: unit.label.clone(),
            parent: unit.parent.clone(),
            head: unit.head.clone(),
            team: unit.team.as_ref().map(|team| {
                TeamPlace::new(unit.id.clone(), unit.label.clone(), team.node.clone())
                    .with_department(unit.parent.clone())
                    .with_plan(unit.plan.clone())
            }),
            weekly_budget_usd: unit.weekly_budget_usd,
        });
        groups.chain(teams).chain(in_units)
    }

    /// The weekly budget of a unit: its plan's when it has a plan (a team with a plan), its own otherwise
    /// (`weeklyBudgetUsd`, only in a definition written in units). `None` for a unit that has none, or none of that id.
    pub fn unit_budget(&self, id: &Id) -> Option<u32> {
        let unit = self.units().find(|one| &one.id == id)?;
        unit.team
            .and_then(|team| team.plan)
            .map(|plan| plan.weekly_budget_usd)
            .or(unit.weekly_budget_usd)
    }

    /// Whether a unit of this id is there in a definition written in units, where a department and a team are one
    /// kind of thing and share one namespace. Always false for one written with departments and teams, which
    /// allows a department and a team of one id.
    pub fn is_unit_id_taken(&self, id: &Id) -> bool {
        self.is_in_units() && self.units.iter().any(|one| &one.id == id)
    }

    /// Writes a department: replaces the one of its id, or adds it, in the place this shape keeps it (`departments`,
    /// or a unit with no harness). Every command that changes a department goes through it, so it works the same
    /// on an org with departments and one in units. A unit found by its id is changed in place, so a field the
    /// department does not carry stays as it is. It refuses a unit that is a team, which is not a department.
    pub fn put_group(&mut self, group: Department) -> Result<(), String> {
        if !self.is_in_units() {
            match self.departments.iter_mut().find(|one| one.id == group.id) {
                Some(one) => *one = group,
                None => self.departments.push(group),
            }
            return Ok(());
        }
        match self.units.iter_mut().find(|one| one.id == group.id) {
            Some(unit) if unit.team.is_some() => {
                return Err(format!(
                    "{} is a team, not a department: its harness would be dropped",
                    group.id
                ))
            }
            Some(unit) => {
                unit.label = group.label;
                unit.parent = group.parent;
                unit.head = group.head;
            }
            None => self.units.push(
                OrgUnit::new(group.id, group.label)
                    .with_parent(group.parent)
                    .with_head(group.head),
            ),
        }
        Ok(())
    }

    /// Takes the department of this id out (not a team: see `put_group`); whether there was one.
    pub fn drop_group(&mut self, id: &Id) -> bool {
        let before = self.departments.len() + self.units.len();
        self.departments.retain(|one| &one.id != id);
        self.units.retain(|one| &one.id != id || one.team.is_some());
        before != self.departments.len() + self.units.len()
    }

    /// Writes a team's place: replaces the one of its id, or adds it, in the place this shape keeps it (`teams`, or
    /// a unit with a harness). Every command that changes a team goes through it. A unit found by its id is changed
    /// in place, so its head, and any field a team does not carry, stay as they are. It refuses a unit that is a
    /// department, which a harness does not run.
    pub fn put_team(&mut self, team: TeamPlace) -> Result<(), String> {
        if !self.is_in_units() {
            match self.teams.iter_mut().find(|one| one.id == team.id) {
                Some(one) => *one = team,
                None => self.teams.push(team),
            }
            return Ok(());
        }
        match self.units.iter_mut().find(|one| one.id == team.id) {
            Some(unit) => {
                let Some(harness) = unit.team.as_mut() else {
                    return Err(format!(
                        "{} is a department, not a team: it would become one",
                        team.id
                    ));
                };
                harness.node = team.node;
                unit.label = team.label;
                unit.parent = team.department;
                unit.plan = team.plan;
            }
            None => self.units.push(
                OrgUnit::new(team.id, team.label)
                    .with_parent(team.department)
                    .with_team(team.node)
                    .with_plan(team.plan),
            ),
        }
        Ok(())
    }

    /// Takes the team of this id out; whether there was one.
    pub fn drop_team(&mut self, id: &Id) -> bool {
        let before = self.teams.len() + self.units.len();
        self.teams.retain(|one| &one.id != id);
        self.units.retain(|one| &one.id != id || one.team.is_none());
        before != self.teams.len() + self.units.len()
    }

    /// The same definition with these units, in a definition written in units (its `shape` is set by `lift`).
    pub fn with_units(self, units: Vec<OrgUnit>) -> Self {
        Self { units, ..self }
    }

    /// The same definition naming `head` as the org's head, in a definition written in units.
    pub fn with_head(self, head: Option<Id>) -> Self {
        Self { head, ..self }
    }

    /// Unit `id` as it is written, in a definition written in units, for a reader of what `units()` does not carry.
    pub fn written_unit(&self, id: &Id) -> Option<&OrgUnit> {
        self.units.iter().find(|one| &one.id == id)
    }

    /// The targets of unit `unit` as the definition states them; none for a unit it does not have, and in a
    /// definition written with departments and teams, which has no targets.
    pub fn targets_of(&self, unit: &Id) -> &[crate::target::Target] {
        self.units
            .iter()
            .find(|one| &one.id == unit)
            .map_or(&[], |one| one.targets.as_slice())
    }

    /// The units as written, in a definition written in units, for the commands that change them. Every reader
    /// goes through `units()`.
    pub fn units_mut(&mut self) -> &mut Vec<OrgUnit> {
        &mut self.units
    }

    /// The same definition with these agents. They are read only in a definition written in units, which refuses
    /// them otherwise.
    pub fn with_agents(self, agents: Vec<Agent>) -> Self {
        Self { agents, ..self }
    }

    /// The same definition describing these nodes. They are read only in a definition written in units, which refuses
    /// them otherwise.
    pub fn with_nodes(self, nodes: Vec<crate::org_nodes::OrgNode>) -> Self {
        Self { nodes, ..self }
    }

    /// The nodes the org describes, in a definition written in units (none otherwise).
    pub fn nodes(&self) -> &[crate::org_nodes::OrgNode] {
        &self.nodes
    }

    /// The agents of the org, in a definition written in units (none otherwise).
    pub fn agents(&self) -> &[Agent] {
        &self.agents
    }

    /// The unit a member is in: `unit` in a definition written in units, `department` otherwise.
    pub fn unit_of(&self, person: &Person) -> Option<Id> {
        if self.is_in_units() {
            person.unit.clone()
        } else {
            person.department.clone()
        }
    }

    /// The unit a seat is in: `unit` in a definition written in units, `department` otherwise.
    pub fn seat_unit(&self, seat: &Seat) -> Option<Id> {
        if self.is_in_units() {
            seat.unit.clone()
        } else {
            seat.department.clone()
        }
    }

    /// The unit a member is placed in, a team too, in a definition written in units; none in one written with
    /// departments, where `department_of` says the place.
    pub fn placed_unit_of(&self, person: &Person) -> Option<Id> {
        self.is_in_units().then(|| self.unit_of(person)).flatten()
    }

    /// The unit a seat is placed in, as `placed_unit_of`.
    pub fn placed_seat_unit(&self, seat: &Seat) -> Option<Id> {
        self.is_in_units().then(|| self.seat_unit(seat)).flatten()
    }

    /// The department a member is shown in: the nearest unit at or above their place that is not a team
    /// (`group_at_or_above`), which a reader written for departments and teams knows. In a definition with
    /// departments it is their department.
    pub fn department_of(&self, person: &Person) -> Option<Id> {
        self.unit_of(person)
            .and_then(|unit| self.group_at_or_above(&unit))
    }

    /// The department a seat is shown in, as `department_of`.
    pub fn seat_department(&self, seat: &Seat) -> Option<Id> {
        self.seat_unit(seat)
            .and_then(|unit| self.group_at_or_above(&unit))
    }

    /// `person` in `unit` (or in none), written in the field of this definition's shape. Every command that
    /// places a member goes through it, so a member added to an org written in units is never given a department.
    pub fn person_in(&self, person: Person, unit: Option<Id>) -> Person {
        person.placed(unit, self.is_in_units())
    }

    /// `seat` in `unit` (or in none), written in the field of this definition's shape, as `person_in`.
    pub fn seat_in(&self, seat: Seat, unit: Option<Id>) -> Seat {
        seat.placed(unit, self.is_in_units())
    }

    /// Whether `id` is a participant of the org that signs no decision: one of its agents, or a member that is an
    /// account that only hosts teams. A request addressed to one goes to the team's owner instead.
    pub fn signs_no_decision(&self, id: &Id) -> bool {
        self.agents.iter().any(|agent| &agent.id == id)
            || self.people.iter().any(|one| &one.id == id && one.is_node())
    }

    /// Whether a member or a seat may be in `id`: a department, in a definition written with departments and
    /// teams; any unit, a team too, in one written in units.
    pub fn may_hold(&self, id: &Id) -> bool {
        self.holder(id).is_some()
    }

    /// The unit a parent or a member's unit names, as a unit that may hold others: in a definition written with
    /// departments only a department does; in one written in units any unit does, a team too.
    fn holder(&self, id: &Id) -> Option<Unit> {
        if self.is_in_units() {
            self.units().find(|unit| &unit.id == id)
        } else {
            self.groups().find(|one| &one.id == id).map(|group| Unit {
                id: group.id,
                label: group.label,
                parent: group.parent,
                head: group.head,
                team: None,
                weekly_budget_usd: None,
            })
        }
    }

    /// The nearest unit at or above `id` that is not a team: `id` itself when it is one, else the units above it
    /// in turn; `None` when there is none, or when `id` names no unit. A person or a seat sits in any unit in a
    /// definition written in units, a team too, where a department is what a reader written for departments and
    /// teams (an app, a screen) knows a place by; this is the department it shows. In a definition written with
    /// departments, a department is itself, and a team is its department.
    pub fn group_at_or_above(&self, id: &Id) -> Option<Id> {
        if !self.is_in_units() {
            return match self.groups().find(|one| &one.id == id) {
                Some(group) => Some(group.id),
                None => self.team(id).and_then(|team| team.department),
            };
        }
        let mut at = Some(id.clone());
        for _ in 0..=self.units.len() {
            let unit = self.units.iter().find(|one| Some(&one.id) == at.as_ref())?;
            if unit.team.is_none() {
                return Some(unit.id.clone());
            }
            at = unit.parent.clone();
        }
        None
    }

    /// The same org written with departments and teams, which an app that reads only that shape decodes (the
    /// Client API serves it for a definition written in units, agency#674, section 5): the units that are not
    /// teams are `departments`, the units that are teams are `teams`, and every place a unit is named (a team's
    /// department, a department's parent, a person's or a seat's department) is `group_at_or_above` it, since a
    /// department is never a team there. A department's head is kept when it is a person, and left out when it is
    /// an agent. The agents, the org's head and what a member's account is (`kind`) are left out. A definition
    /// written with departments is returned as it is.
    pub fn to_departments_and_teams(&self) -> OrgDefinition {
        if !self.is_in_units() {
            return self.clone();
        }
        let is_person = |id: &Id| self.people.iter().any(|person| &person.id == id);
        let above = |place: &Option<Id>| place.as_ref().and_then(|id| self.group_at_or_above(id));
        let departments = self
            .units
            .iter()
            .filter(|unit| unit.team.is_none())
            .map(|unit| Department {
                id: unit.id.clone(),
                label: unit.label.clone(),
                // A department's parent is the department above it, never a team.
                parent: above(&unit.parent),
                head: unit.head.clone().filter(is_person),
            })
            .collect();
        let teams = self
            .teams()
            .map(|team| {
                let department = above(&team.department);
                team.with_department(department)
            })
            .collect();
        // An account that only hosts teams is no person, so a reader written for people only does not list it.
        let people = self
            .people
            .iter()
            .filter(|person| !person.is_node())
            .cloned()
            .map(|mut person| {
                person.department = above(&person.unit);
                person.unit = None;
                person.kind = None;
                person
            })
            .collect();
        let seats = self
            .seats
            .iter()
            .cloned()
            .map(|mut seat| {
                seat.department = above(&seat.unit);
                seat.unit = None;
                seat
            })
            .collect();
        let mut shown = self.clone();
        shown.departments = departments;
        shown.teams = teams;
        shown.people = people;
        shown.seats = seats;
        shown.shape = None;
        shown.head = None;
        shown.units = vec![];
        shown.agents = vec![];
        shown
    }

    /// Who heads the org: the head it names, in a definition written in units, else the person whose account is the
    /// root's, or no one when the root's account is no person of the org. The root is an authority; the head is a
    /// place in the structure, and holds no authority.
    pub fn head(&self) -> Option<&Id> {
        if let Some(head) = self.head.as_ref().filter(|_| self.is_in_units()) {
            return Some(head);
        }
        self.people
            .iter()
            .find(|person| person.account == self.root.account)
            .map(|person| &person.id)
    }

    /// Whom `party` (a person, or an agent) reports to: the head of the unit it is in, or for that unit's head the
    /// nearest head above it, and in the end the org's head. The org's head reports to no one, and a party the org
    /// does not have reports to no one.
    pub fn reports_to(&self, party: &Id) -> Option<Id> {
        let person = self.people.iter().find(|person| &person.id == party);
        let agent = self.agents.iter().find(|agent| &agent.id == party);
        let mut at = match (person, agent) {
            (Some(person), _) => self.unit_of(person),
            (None, Some(agent)) => agent.unit.clone(),
            (None, None) => return None,
        };
        let head = self.head().cloned();
        if head.as_ref() == Some(party) {
            return None;
        }
        for _ in 0..=(self.departments.len() + self.units.len()) {
            let Some(unit) = at.as_ref().and_then(|id| self.holder(id)) else {
                break;
            };
            if let Some(unit_head) = unit.head.filter(|one| one != party) {
                return Some(unit_head);
            }
            at = unit.parent;
        }
        head
    }

    /// The team whose view says what `party` is doing: the nearest unit at or above the party's own that has a team (a
    /// person or an agent in a unit under a team is in that team, and the climb ends at the first team, so a team never
    /// takes in what is below a unit that has a team of its own). None for a party in no unit, in a unit the definition
    /// does not hold, in units none of which has a team, and one the org does not have. A node account that only hosts
    /// teams is no one's team member.
    pub fn team_of(&self, party: &Id) -> Option<Id> {
        let person = self
            .people
            .iter()
            .find(|person| &person.id == party && person.kind.is_none());
        let agent = self.agents.iter().find(|agent| &agent.id == party);
        let mut at = match (person, agent) {
            (Some(person), _) => self.unit_of(person),
            (None, Some(agent)) => agent.unit.clone(),
            (None, None) => return None,
        };
        for _ in 0..=(self.departments.len() + self.units.len()) {
            let unit = at.as_ref().and_then(|id| self.holder(id))?;
            if unit.team.is_some() {
                return Some(unit.id);
            }
            at = unit.parent;
        }
        None
    }
}

#[cfg(test)]
mod tests;
