//! The parts of an org definition written in units (shape 2, agency#674): units that nest, a harness as what makes
//! a unit a team, agents with no key, heads, and accounts that only host teams. Each is optional in the definition
//! and left out when absent, so a definition written before units keeps its canonical JSON and its signature.
use crate::org::TeamPlan;
use crate::Id;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The shape of a definition written in units. A definition without `shape` is written with departments and teams.
pub const UNIT_SHAPE: u8 = 2;
/// The most units a definition holds.
pub const MAX_UNITS: usize = 200;
/// The most agents a definition holds.
pub const MAX_AGENTS: usize = 500;
/// How deep units nest: a unit at the top is at depth 1.
pub const MAX_UNIT_DEPTH: usize = 16;

/// A unit of the org: an area that holds people, agents and other units, and that a harness may run (`team`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct OrgUnit {
    pub id: Id,
    pub label: String,
    /// The unit it is in. Left out for a unit at the top.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Id>,
    /// Who heads it: a person or an agent of the org. A head holds no authority.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<Id>,
    /// Set when a harness runs the unit, which makes it a team.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<UnitTeam>,
    /// What the org intends for the team. Only a unit with `team` has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<TeamPlan>,
    /// The most the unit is meant to spend in a week, in whole US dollars at API prices (agency#1510, capability
    /// `unitBudgets`). A unit with a `plan` has none: its budget is its plan's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weekly_budget_usd: Option<u32>,
    /// Where the org says KPIs should be, by when (`unitTargets`). Left out when empty, so a version signed before
    /// keeps its bytes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<crate::target::Target>>", optional)]
    pub targets: Vec<crate::target::Target>,
    /// The holder of an agent-held delegation that added it (`agent_unit_keys`): which no version changes after. Left
    /// out for what the root, or no delegation, added.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) added_by: Option<Id>,
}

impl OrgUnit {
    /// A unit at the top, with no head, no team and no plan.
    pub fn new(id: Id, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            parent: None,
            head: None,
            team: None,
            plan: None,
            weekly_budget_usd: None,
            targets: vec![],
            added_by: None,
        }
    }

    /// Who added it, when an agent-held delegation did.
    pub fn added_by(&self) -> Option<&Id> {
        self.added_by.as_ref()
    }

    /// The same unit, added by the holder `added_by` of an agent-held delegation.
    pub fn with_added_by(self, added_by: Option<Id>) -> Self {
        Self { added_by, ..self }
    }

    pub fn with_parent(self, parent: Option<Id>) -> Self {
        Self { parent, ..self }
    }

    pub fn with_head(self, head: Option<Id>) -> Self {
        Self { head, ..self }
    }

    /// The same unit with these targets.
    pub fn with_targets(self, targets: Vec<crate::target::Target>) -> Self {
        Self { targets, ..self }
    }

    /// The same unit, run by a harness on the node at `node`.
    pub fn with_team(self, node: impl Into<String>) -> Self {
        Self {
            team: Some(UnitTeam {
                node: node.into(),
                talk: None,
                owner: None,
                participants: std::collections::BTreeMap::new(),
                practices: None,
                working_settings: std::collections::BTreeMap::new(),
            }),
            ..self
        }
    }

    /// The same unit, its team taking messages to its agents from these custodies (`None`: the default). A unit that
    /// is not a team stays as it is.
    pub fn with_talk_custody(self, custody: Option<Vec<crate::org::Custody>>) -> Self {
        let talk = custody.map(|custody| crate::team_talk::TeamTalk { custody });
        Self {
            team: self.team.map(|team| UnitTeam { talk, ..team }),
            ..self
        }
    }

    pub fn with_plan(self, plan: Option<TeamPlan>) -> Self {
        Self { plan, ..self }
    }

    /// The same unit with `weekly_budget_usd` as its own weekly budget (`None` takes it away).
    pub fn with_weekly_budget_usd(self, weekly_budget_usd: Option<u32>) -> Self {
        Self {
            weekly_budget_usd,
            ..self
        }
    }

    /// The same unit, its team working by `practices` (`None` takes them away). A unit that is not a team stays as it
    /// is.
    pub fn with_practices(self, practices: Option<String>) -> Self {
        Self {
            team: self.team.map(|team| UnitTeam { practices, ..team }),
            ..self
        }
    }

    /// The same unit, its team working with `settings` (empty takes them away). A unit that is not a team stays as it
    /// is.
    pub fn with_working_settings(self, settings: crate::working_settings::WorkingSettings) -> Self {
        Self {
            team: self.team.map(|team| UnitTeam {
                working_settings: settings,
                ..team
            }),
            ..self
        }
    }

    /// The same unit, run by no harness: no longer a team.
    pub fn without_team(self) -> Self {
        Self { team: None, ..self }
    }
}

/// Where the harness that runs a unit runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct UnitTeam {
    /// The node's origin (http or https, no path).
    pub node: String,
    /// Which devices may write to the team's agents (capability `teamTalkCustody`). Left out while the org sets
    /// nothing, and the team's node and harness then take messages from the hardware only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub talk: Option<crate::team_talk::TeamTalk>,
    /// The member a request with no addressee goes to (capability `teamParticipants`). Left out while the org names
    /// none, and the team's node then reads its own configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub owner: Option<Id>,
    /// The participant name of each agent and member of the team, as its harness knows them, mapped to the id the org
    /// knows them by (capability `teamParticipants`). Only beside `owner`, and left out when empty.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    #[ts(as = "Option<std::collections::BTreeMap<Id, Id>>", optional)]
    pub participants: std::collections::BTreeMap<Id, Id>,
    /// The working rules every agent of the team follows (capability `agentSettings`): one text, at most
    /// `agent_settings::MAX_PRACTICES_BYTES`. Left out while the org says none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub practices: Option<String>,
    /// The settings the team's runtime works with (capability `teamWorkingSettings`): named sections, each a JSON value
    /// the node does not read inside (`working_settings`). Left out while the org says none.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    #[ts(optional, type = "Record<string, unknown>")]
    pub working_settings: crate::working_settings::WorkingSettings,
}

/// An agent of the org: it has an id and a place, and no key, no account and no devices. It is never a member, so
/// it signs nothing and answers nothing; which harness runs it is the node's configuration. How it works (its job, its
/// brief, what it runs on) is in its entry when the org says it (capability `agentSettings`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct Agent {
    pub id: Id,
    pub label: String,
    /// The unit it is in. Left out for an agent in no unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<Id>,
    /// What it is there for, in a few words. Left out while the org says nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<String>,
    /// The words it is started with. Left out while the org says none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brief: Option<String>,
    /// The product, model and effort that run it. Left out while the org says nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runs_on: Option<crate::agent_settings::RunsOn>,
    /// The holder of an agent-held delegation that added it (`agent_unit_keys`): which no version changes after. Left
    /// out for what the root, or no delegation, added.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) added_by: Option<Id>,
}

impl Agent {
    pub fn new(id: Id, label: impl Into<String>, unit: Option<Id>) -> Self {
        Self {
            id,
            label: label.into(),
            unit,
            job: None,
            brief: None,
            runs_on: None,
            added_by: None,
        }
    }

    /// The same agent, there for `job` (`None` takes it away).
    pub fn with_job(self, job: Option<String>) -> Self {
        Self { job, ..self }
    }

    /// The same agent, started with `brief` (`None` takes it away).
    pub fn with_brief(self, brief: Option<String>) -> Self {
        Self { brief, ..self }
    }

    /// The same agent, run by `runs_on` (`None` takes it away).
    pub fn with_runs_on(self, runs_on: Option<crate::agent_settings::RunsOn>) -> Self {
        Self { runs_on, ..self }
    }

    /// Who added it, when an agent-held delegation did.
    pub fn added_by(&self) -> Option<&Id> {
        self.added_by.as_ref()
    }

    /// The same agent, added by the holder `added_by` of an agent-held delegation.
    pub fn with_added_by(self, added_by: Option<Id>) -> Self {
        Self { added_by, ..self }
    }
}

/// What a member's account is, when it is not a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemberKind {
    /// An account that only hosts teams: it signs reads and runs harnesses, and is no one on the org's chart.
    Node,
}

/// The structure of a definition written in units: none of the fields of one written with departments and teams
/// (the two shapes never mix), units that exist and nest without a cycle and not too deep, agents in units that
/// exist, and heads that are people or agents.
pub(crate) fn validate(definition: &crate::org::OrgDefinition) -> Result<(), String> {
    use crate::org::{is_node_origin, label_ok};
    use std::collections::{HashMap, HashSet};
    let has_old_fields = !definition.departments.is_empty()
        || !definition.teams.is_empty()
        || definition.people.iter().any(|p| p.department.is_some())
        || definition
            .seats
            .iter()
            .any(|seat| seat.department.is_some());
    if has_old_fields {
        return Err(
            "a definition written in units has a department, a team, or a department of a person or a seat"
                .into(),
        );
    }
    if definition.units.len() > MAX_UNITS {
        return Err(format!("an org has at most {MAX_UNITS} units"));
    }
    if definition.agents.len() > MAX_AGENTS {
        return Err(format!("an org has at most {MAX_AGENTS} agents"));
    }
    let mut parent_of = HashMap::new();
    for unit in &definition.units {
        if parent_of.insert(&unit.id, unit.parent.as_ref()).is_some() {
            return Err(format!("unit {} appears twice", unit.id));
        }
    }
    for unit in &definition.units {
        if !label_ok(&unit.label) {
            return Err(format!("malformed label of unit {}", unit.id));
        }
        if let Some(parent) = &unit.parent {
            if !parent_of.contains_key(parent) {
                return Err(format!(
                    "unit {} is in unit {parent}, which the org does not have",
                    unit.id
                ));
            }
        }
        if unit
            .team
            .as_ref()
            .is_some_and(|team| !is_node_origin(&team.node))
        {
            return Err(format!("unit {}'s team has a malformed node URL", unit.id));
        }
        if let Some(talk) = unit.team.as_ref().and_then(|team| team.talk.as_ref()) {
            crate::team_talk::check_talk_custody(&talk.custody)
                .map_err(|why| format!("unit {}'s team: {why}", unit.id))?;
        }
        if let Some(team) = &unit.team {
            crate::team_participants::check(definition, &unit.id, team)
                .map_err(|why| format!("unit {}'s team: {why}", unit.id))?;
        }
        if let Some(practices) = unit.team.as_ref().and_then(|team| team.practices.as_ref()) {
            crate::agent_settings::check_practices(practices)
                .map_err(|why| format!("unit {}'s team: {why}", unit.id))?;
        }
        if let Some(team) = &unit.team {
            crate::working_settings::check_working_settings(&team.working_settings)
                .map_err(|why| format!("unit {}'s team: {why}", unit.id))?;
        }
        if unit.plan.is_some() && unit.team.is_none() {
            return Err(format!("unit {} has a plan and no team", unit.id));
        }
        // One unit never has two budgets: a team with a plan has the plan's.
        if unit.plan.is_some() && unit.weekly_budget_usd.is_some() {
            return Err(format!(
                "unit {} has a plan and a weekly budget of its own: its budget is its plan's",
                unit.id
            ));
        }
        let mut depth = 1;
        let mut at = unit.parent.as_ref();
        while let Some(id) = at {
            depth += 1;
            if id == &unit.id || depth > MAX_UNIT_DEPTH {
                return Err(format!(
                    "unit {} is under itself, or more than {MAX_UNIT_DEPTH} units deep",
                    unit.id
                ));
            }
            at = parent_of.get(id).copied().flatten();
        }
    }
    let is_unit = |id: &Option<Id>| id.as_ref().is_none_or(|one| parent_of.contains_key(one));
    for agent in &definition.agents {
        if !label_ok(&agent.label) || !is_unit(&agent.unit) {
            return Err(format!(
                "agent {} has a malformed label or a unit the org does not have",
                agent.id
            ));
        }
        crate::agent_settings::check_agent(agent)?;
    }
    if let Some(person) = definition.people.iter().find(|p| !is_unit(&p.unit)) {
        return Err(format!("{} is in a unit the org does not have", person.id));
    }
    check_node_accounts(definition)?;
    crate::org_nodes::validate(definition)?;
    let may_head: HashSet<&Id> = definition
        .people
        .iter()
        .filter(|p| p.kind.is_none())
        .map(|p| &p.id)
        .chain(definition.agents.iter().map(|a| &a.id))
        .collect();
    for head in required_parties(definition) {
        if !may_head.contains(head) {
            return Err(format!(
                "{head} heads a unit or the org, and is not a person or an agent of it"
            ));
        }
    }
    Ok(())
}

/// These parties must still be present while a unit or the org names them as head.
/// Naming one confers no authority.
pub fn required_parties(definition: &crate::org::OrgDefinition) -> impl Iterator<Item = &Id> {
    definition
        .units
        .iter()
        .filter_map(|unit| unit.head.as_ref())
        .chain(definition.head.as_ref())
}

/// The definition written in units that says what `definition`, written with departments and teams, says: its
/// departments become units with no team, in their order, then its teams become units with a team, in their
/// order, each under its department; the department of each person and seat becomes its unit. It has no agents
/// and names no head, so the org's head stays the root's person. This order is part of the protocol: the version
/// that moves an org to units is exactly this, and every node works it out the same way (docs/protocol.md, "Org
/// definition"). A department and a team that share an id can't be one unit each, so such an org is refused,
/// never renamed.
pub fn lift(definition: &crate::org::OrgDefinition) -> Result<crate::org::OrgDefinition, String> {
    if definition.shape.is_some() {
        return Err("the definition is already written in units".into());
    }
    if let Some(team) = definition
        .teams
        .iter()
        .find(|team| definition.departments.iter().any(|one| one.id == team.id))
    {
        return Err(format!(
            "department {0} and team {0} share an id; give the department another id first",
            team.id
        ));
    }
    let departments = definition.departments.iter().map(|department| {
        OrgUnit::new(department.id.clone(), department.label.clone())
            .with_parent(department.parent.clone())
            .with_head(department.head.clone())
    });
    let teams = definition.teams.iter().map(|team| {
        OrgUnit::new(team.id.clone(), team.label.clone())
            .with_parent(team.department.clone())
            .with_team(team.node.clone())
            .with_plan(team.plan.clone())
    });
    let mut lifted = definition.clone();
    lifted.shape = Some(UNIT_SHAPE);
    lifted.units = departments.chain(teams).collect();
    lifted.departments = vec![];
    lifted.teams = vec![];
    for person in &mut lifted.people {
        person.unit = person.department.take();
    }
    for seat in &mut lifted.seats {
        seat.unit = seat.department.take();
    }
    Ok(lifted)
}

/// Whether `next` may follow `now` as far as their shapes go. A definition written in units is followed only by
/// one written in units, and one written with departments and teams by either: by its own shape, or once, by the
/// version that moves it to units, which is exactly its lift with the next version, link and time. Only the root
/// key signs it: a version the recovery key signs must equal what a recovery may change (`succession`), which
/// keeps the shape, so a move signed so is refused there, before this.
pub fn check_shape_change(
    now: &crate::org::OrgDefinition,
    next: &crate::org::OrgDefinition,
) -> Result<(), String> {
    match (now.shape, next.shape) {
        (Some(_), None) => {
            Err("a definition written in units is followed only by one in units".into())
        }
        (None, Some(_)) => {
            let mut expected = lift(now)?;
            expected.version = next.version;
            expected.prev = next.prev.clone();
            expected.at = next.at.clone();
            // The agents and the heads are what the move may add: they hold no key and no authority, and the lift
            // names none, so a root that wants the chart to show them at once does not need a version for each.
            expected.agents = next.agents.clone();
            expected.head = next.head.clone();
            let heads: Vec<(&Id, &Option<Id>)> = next
                .units
                .iter()
                .map(|unit| (&unit.id, &unit.head))
                .collect();
            if expected.units.len() == heads.len() {
                for (unit, (id, head)) in expected.units.iter_mut().zip(heads) {
                    if &unit.id == id {
                        unit.head = head.clone();
                    }
                }
            }
            if &expected != next {
                return Err(
                    "the version that moves an org to units changes nothing else but the agents and the heads: it is the lift of the one before"
                        .into(),
                );
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// An account that only hosts teams (`kind: node`) is no one on the org's chart and acts for no one: it has no
/// devices, so it never signs a decision (nor is it a hosted member, which has a device and no account key); it sits
/// in no unit and took no seat; no seat or external party names it to answer for them; and it is not the
/// root's account, whose person heads the org when no head is named.
fn check_node_accounts(definition: &crate::org::OrgDefinition) -> Result<(), String> {
    let nodes: Vec<&crate::org::Person> = definition
        .people
        .iter()
        .filter(|person| person.kind.is_some())
        .collect();
    for node in &nodes {
        let acts_as_a_person = !node.devices.is_empty()
            || node.unit.is_some()
            || !node.formerly.is_empty()
            || !node.ask_about.is_empty();
        if acts_as_a_person {
            return Err(format!(
                "{} is a node account and has a device, a unit, or a seat it took",
                node.id
            ));
        }
        if node.account == definition.root.account {
            return Err(format!(
                "{} is a node account and the root's account",
                node.id
            ));
        }
    }
    let relays = definition.seats.iter().flat_map(|seat| &seat.relays).chain(
        definition
            .externals
            .iter()
            .flat_map(|external| &external.relays),
    );
    for relay in relays {
        if nodes.iter().any(|node| &node.id == relay) {
            return Err(format!(
                "{relay} is a node account and answers for a seat or an external party"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
