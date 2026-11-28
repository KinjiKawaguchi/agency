//! Changes to an org in units that are written as one version (agency#821), and the move to units that carries
//! the agents and the heads its teams' runtimes report. The root key signs each version only with the owner's
//! presence, so a reorganization is one version whatever it changes, and it is all or nothing: a change the org
//! refuses writes nothing.
use crate::departments::held_by;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs::amend;
use crate::units::{
    check_agent_unit, check_head, check_unit_links, headed_by, is_party, not_found, require_units,
};
use crate::views::runtime_view;
use agency_proto::org::{label_ok_to_write, printable, SignedOrg};
use agency_proto::org_units::{lift, Agent, OrgUnit};
use agency_proto::runtime::is_reserved_name;
use agency_proto::view::{PersonKind, PersonRole};
use agency_proto::{Id, OrgDefinition};
use serde::{Deserialize, Deserializer};

/// A field a file may leave alone (absent), set (a value) or clear (`null`).
fn set_or_clear<'de, D, T>(from: D) -> std::result::Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(from).map(Some)
}

/// A unit to add, or to change when the org has one of this id. A new unit needs its label. A unit that a harness
/// runs is changed here too (its label, parent and head); where it runs is `team-move`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnitEntry {
    pub id: Id,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default, deserialize_with = "set_or_clear")]
    pub parent: Option<Option<Id>>,
    #[serde(default, deserialize_with = "set_or_clear")]
    pub head: Option<Option<Id>>,
}

/// An agent to add, or to change when the org has one of this id. A new agent needs its label.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentEntry {
    pub id: Id,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default, deserialize_with = "set_or_clear")]
    pub unit: Option<Option<Id>>,
}

/// What to take out, after everything else is applied: so a file can move a head off an agent and remove the
/// agent, or empty a unit and remove it, in one version.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Removal {
    #[serde(default)]
    pub units: Vec<Id>,
    #[serde(default)]
    pub agents: Vec<Id>,
}

/// The changes of one version: units and agents to add or change, the org's head, and what to remove.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Reorganization {
    #[serde(default)]
    pub units: Vec<UnitEntry>,
    #[serde(default)]
    pub agents: Vec<AgentEntry>,
    #[serde(default, deserialize_with = "set_or_clear")]
    pub head: Option<Option<Id>>,
    #[serde(default)]
    pub remove: Removal,
}

fn twice(what: &str, ids: impl Iterator<Item = Id>) -> Result<()> {
    let mut seen = std::collections::HashSet::new();
    for id in ids {
        if !seen.insert(id.clone()) {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("{what} {id} is listed twice"),
            ));
        }
    }
    Ok(())
}

fn about(what: &str, id: &Id) -> impl Fn(Error) -> Error {
    let named = format!("{what} {id}");
    move |error| Error::new(error.kind, format!("{named}: {}", error.message))
}

fn needs_label(label: Option<&String>) -> Result<String> {
    label
        .cloned()
        .ok_or_else(|| Error::bad_request("a new one needs its label"))
}

fn apply_units(body: &mut OrgDefinition, entries: &[UnitEntry]) -> Result<()> {
    for entry in entries {
        let found = body.units_mut().iter().position(|one| one.id == entry.id);
        let unit = match found {
            Some(at) => {
                let mut unit = body.units_mut()[at].clone();
                unit.label = entry.label.clone().unwrap_or(unit.label);
                unit.parent = entry.parent.clone().unwrap_or(unit.parent);
                unit.head = entry.head.clone().unwrap_or(unit.head);
                body.units_mut()[at] = unit;
                continue;
            }
            None => OrgUnit::new(entry.id.clone(), needs_label(entry.label.as_ref())?)
                .with_parent(entry.parent.clone().flatten())
                .with_head(entry.head.clone().flatten()),
        };
        body.units_mut().push(unit);
    }
    Ok(())
}

fn apply_agents(body: &mut OrgDefinition, entries: &[AgentEntry]) -> Result<()> {
    let mut agents = body.agents().to_vec();
    for entry in entries {
        match agents.iter_mut().find(|one| one.id == entry.id) {
            Some(agent) => {
                agent.label = entry.label.clone().unwrap_or_else(|| agent.label.clone());
                agent.unit = entry.unit.clone().unwrap_or_else(|| agent.unit.clone());
            }
            None => {
                if is_party(body, &entry.id) {
                    return Err(Error::new(
                        ErrorKind::Conflict,
                        "it is the id of a member, seat, external party or agent already",
                    ))
                    .map_err(about("agent", &entry.id));
                }
                let label = needs_label(entry.label.as_ref()).map_err(about("agent", &entry.id))?;
                let unit = entry.unit.clone().flatten();
                agents.push(Agent::new(entry.id.clone(), label, unit));
            }
        }
    }
    *body = body.clone().with_agents(agents);
    Ok(())
}

/// Every link of what the changes touched: a parent that is a unit, a head that is a person or an agent, an
/// agent in a unit.
fn check_links(body: &OrgDefinition, change: &Reorganization) -> Result<()> {
    for entry in &change.units {
        let unit = body
            .units()
            .find(|one| one.id == entry.id)
            .ok_or_else(|| not_found("unit", &entry.id, &body.org))?;
        let as_written = OrgUnit::new(unit.id.clone(), unit.label.clone())
            .with_parent(unit.parent.clone())
            .with_head(unit.head.clone());
        check_unit_links(body, &as_written).map_err(about("unit", &entry.id))?;
    }
    for entry in &change.agents {
        let unit = body
            .agents()
            .iter()
            .find(|one| one.id == entry.id)
            .and_then(|one| one.unit.clone());
        check_agent_unit(body, &unit).map_err(about("agent", &entry.id))?;
    }
    if let Some(Some(head)) = &change.head {
        check_head(body, head).map_err(about("the org's head", head))?;
    }
    Ok(())
}

fn remove_units_and_agents(body: &mut OrgDefinition, removal: &Removal) -> Result<()> {
    for id in &removal.units {
        if !body.is_unit_id_taken(id) {
            return Err(not_found("unit", id, &body.org));
        }
        let held = held_by(body, id);
        if !held.is_empty() {
            let still = Error::new(
                ErrorKind::Conflict,
                format!("it still holds {}", held.join(", ")),
            );
            return Err(still).map_err(about("unit", id));
        }
        body.units_mut().retain(|one| &one.id != id);
    }
    for id in &removal.agents {
        if !body.agents().iter().any(|one| &one.id == id) {
            return Err(not_found("agent", id, &body.org));
        }
        let headed = headed_by(body, id);
        if !headed.is_empty() {
            let heads = Error::new(
                ErrorKind::Conflict,
                format!("it heads {}", headed.join(", ")),
            );
            return Err(heads).map_err(about("agent", id));
        }
        let kept = body.agents().iter().filter(|one| &one.id != id).cloned();
        *body = body.clone().with_agents(kept.collect());
    }
    Ok(())
}

/// Applies `change` to `body`, an org in units. Nothing is kept of a change that fails: the caller drops `body`.
pub fn apply(body: &mut OrgDefinition, change: &Reorganization) -> Result<()> {
    require_units(body)?;
    twice("unit", change.units.iter().map(|one| one.id.clone()))?;
    twice("agent", change.agents.iter().map(|one| one.id.clone()))?;
    apply_units(body, &change.units)?;
    apply_agents(body, &change.agents)?;
    if let Some(head) = &change.head {
        *body = body.clone().with_head(head.clone());
    }
    check_links(body, change)?;
    remove_units_and_agents(body, &change.remove)
}

/// Writes `change` to an org in units as one version, on the root's node. A unit that a harness runs from this
/// node's config is not removed (take it out of the config first, as for `team-remove`).
pub fn reorganize(node: &Node, org: &Id, change: &Reorganization) -> Result<SignedOrg> {
    if let Some(id) = change
        .remove
        .units
        .iter()
        .find(|id| node.config().hosted(org, id).is_some())
    {
        return crate::teams::remove(node, org, id);
    }
    amend(node, org, |body| apply(body, change))
}

/// What moving an org to units would write: the changes on top of the lift, and the plan for a person to read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovePlan {
    pub change: Reorganization,
    pub lines: Vec<String>,
}

/// An id for an agent a runtime names `raw`: the runtime's own name when it is an id, else its lowercase letters
/// and digits with `-` between them; with the team's id before it when the org has the id already (or a runtime
/// reserves it). `None` when no id can be made of it.
fn agent_id(raw: &str, team: &Id, is_taken: impl Fn(&Id) -> bool) -> Option<Id> {
    let slug: String = raw
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let slug = slug.trim_matches('-').to_owned();
    if slug.is_empty() {
        return None;
    }
    let free = |id: &Id| !is_taken(id) && !is_reserved_name(id);
    let plain = Id::parse(&slug).ok().filter(free);
    let cut = |text: String| text.chars().take(40).collect::<String>();
    plain.or_else(|| {
        let prefixed = cut(format!("{team}-{slug}"));
        Id::parse(prefixed.trim_end_matches('-')).ok().filter(free)
    })
}

/// The agents and the leads the runtimes of the org's teams on this node report, for the move of `org` to units:
/// an agent for each agent of a team, in its team's unit, and the team's lead as the unit's head when the lead is
/// an agent or a member of the org (a human lead through the team's `people` map). A team on another node is not
/// read: that node's runtime is its own. It reads nothing it is not asked and writes nothing.
pub async fn plan_move(node: &Node, org: &Id) -> Result<MovePlan> {
    let current = crate::orgs::load(node, org)?;
    let lifted = lift(&current.body).map_err(|reason| Error::new(ErrorKind::Conflict, reason))?;
    let mut change = Reorganization::default();
    let mut lines = vec![format!(
        "Org {org} moves to units: {} unit(s), version {}.",
        lifted.units().count(),
        current.body.version + 1
    )];
    let mut taken: Vec<Id> = vec![];
    for team in lifted.teams() {
        let Some(hosted) = node.hosted(org, &team.id) else {
            lines.push(format!(
                "Team {} runs on {}: its agents and lead are not read here, so this version has none for it.",
                team.id,
                printable(&team.node)
            ));
            continue;
        };
        let view = match runtime_view(node, &hosted).await {
            Ok(view) => view,
            Err(error) => {
                lines.push(format!(
                    "Team {}: its runtime did not answer ({}), so this version has no agents or lead for it.",
                    team.id,
                    printable(&error.message)
                ));
                continue;
            }
        };
        let is_taken = |id: &Id| is_party(&lifted, id) || taken.contains(id);
        let mut named: Vec<(String, Id)> = vec![];
        for person in view.people.iter().filter(|p| p.kind == PersonKind::Agent) {
            let label = printable(&person.label);
            let id = agent_id(&person.id, &team.id, |id| {
                is_taken(id) || named.iter().any(|(_, one)| one == id)
            });
            match id {
                Some(id) if label_ok_to_write(&label) => {
                    change.agents.push(AgentEntry {
                        id: id.clone(),
                        label: Some(label),
                        unit: Some(Some(team.id.clone())),
                    });
                    named.push((person.id.clone(), id));
                }
                _ => lines.push(format!(
                    "Team {}: the agent \"{}\" has no id or label the org can hold, so it is left out.",
                    team.id,
                    printable(&person.id)
                )),
            }
        }
        taken.extend(named.iter().map(|(_, id)| id.clone()));
        let lead = view.people.iter().find(|p| p.role == PersonRole::Lead);
        let head = lead.and_then(|lead| match lead.kind {
            PersonKind::Agent => named
                .iter()
                .find(|(raw, _)| raw == &lead.id)
                .map(|(_, id)| id.clone()),
            PersonKind::Human => hosted
                .people
                .get(&lead.id)
                .filter(|id| {
                    lifted
                        .people
                        .iter()
                        .any(|p| &p.id == *id && p.kind.is_none())
                })
                .cloned(),
        });
        if let Some(head) = &head {
            change.units.push(UnitEntry {
                id: team.id.clone(),
                label: None,
                parent: None,
                head: Some(Some(head.clone())),
            });
        }
        let agents: Vec<String> = named.iter().map(|(_, id)| id.to_string()).collect();
        lines.push(format!(
            "Team {}: {} agent(s){}; head {}.",
            team.id,
            agents.len(),
            if agents.is_empty() {
                String::new()
            } else {
                format!(" ({})", agents.join(", "))
            },
            head.map_or(
                "none (its runtime names no lead the org knows)".to_owned(),
                |id| { id.to_string() }
            )
        ));
    }
    Ok(MovePlan { change, lines })
}

/// Signs the move of `org` to units with what `plan_move` found, as one version: the lift of the version before,
/// with the agents and the heads. Whatever the org refuses (an id, a label, a node that does not list `orgUnits`)
/// writes nothing.
pub fn move_to_units(node: &Node, org: &Id, change: &Reorganization) -> Result<SignedOrg> {
    amend(node, org, |body| {
        if body.is_in_units() {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("org {org} is written in units already"),
            ));
        }
        *body = lift(body).map_err(|reason| Error::new(ErrorKind::Conflict, reason))?;
        apply(body, change)
    })
}
