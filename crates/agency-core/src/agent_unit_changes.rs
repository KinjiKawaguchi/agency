//! On the node an agent runs from (agency#2024): the changes below the unit an agent's key is delegated, signed with the
//! key the agent holds in a file and sent to the root's node, which marks them, or holds them for its owner when they
//! arm (a person, a device or a delegation) or go past a limit.
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::reorganize::{self, Reorganization};
use crate::unit_changes::{send, Sent};
use agency_proto::agent_unit_keys::{delegation_of, without_removed, AgentDelegation};
use agency_proto::org::{OrgDefinition, SignedOrg};
use agency_proto::{AccountKey, Id, Signed};

/// Applies `change` below `unit` of `org` as one version signed by the key of `agent`, which holds it, with `note` as the
/// words of whoever asked for it. The root's node marks it (and this node keeps it), or holds it for the owner. When the
/// root's node is further on, the versions in between are taken and the change is signed again on the newest, once.
pub async fn apply_as_agent(
    node: &Node,
    org: &Id,
    unit: &Id,
    agent: &Id,
    key: &AccountKey,
    note: Option<String>,
    change: &Reorganization,
) -> Result<Sent> {
    send(node, org, |current| {
        let at = node.now_text();
        signed(current, &at, unit, agent, key, note.clone(), change)
    })
    .await
}

/// The next version of `current` with `change` made, signed by `key` as the holder of the delegation of `unit`. What the
/// change adds is written as the agent's own (`addedBy`), which is what lets it change that later, and what it removes
/// is taken out of the delegations' lists that name it.
fn signed(
    current: &SignedOrg,
    at: &str,
    unit: &Id,
    agent: &Id,
    key: &AccountKey,
    note: Option<String>,
    change: &Reorganization,
) -> Result<SignedOrg> {
    holds(&current.body, unit, agent, key)?;
    let mut body = OrgDefinition::successor_of(current, at.to_owned());
    reorganize::apply(&mut body, change)?;
    mark_added(&current.body, &mut body, agent);
    retire_removed(&current.body, &mut body);
    let body = without_removed(&current.body, body);
    Signed::sign_agent_unit(body, unit.clone(), agent.clone(), note, key)
        .map_err(|error| Error::internal(error.to_string()))
}

/// Whether `current` delegates `unit` to `agent`'s `key`.
fn holds(definition: &OrgDefinition, unit: &Id, agent: &Id, key: &AccountKey) -> Result<()> {
    let delegation: Option<&AgentDelegation> = delegation_of(definition, unit);
    match delegation {
        None => Err(Error::not_found(format!(
            "unit {unit} of org {} is delegated to no agent",
            definition.org
        ))),
        Some(one) if &one.agent != agent || one.public_key != key.public() => Err(Error::new(
            ErrorKind::Forbidden,
            format!("the key is not the one unit {unit} is delegated to {agent} with"),
        )),
        Some(_) => Ok(()),
    }
}

/// Keeps the ids of the agents `body` removes among the retired ones, as the rule asks of a version of an agent's key: an
/// agent that was removed does not come back under its id.
fn retire_removed(before: &OrgDefinition, body: &mut OrgDefinition) {
    let mut retired = before.retired_agents().to_vec();
    for agent in before.agents() {
        if body.agents().iter().all(|one| one.id != agent.id) && !retired.contains(&agent.id) {
            retired.push(agent.id.clone());
        }
    }
    *body = body.clone().with_retired_agents(retired);
}

/// Writes `agent` as the one that added the units and agents `body` has and `before` has not.
fn mark_added(before: &OrgDefinition, body: &mut OrgDefinition, agent: &Id) {
    let known_units: Vec<Id> = before.units().map(|one| one.id).collect();
    for unit in body.units_mut() {
        if !known_units.contains(&unit.id) {
            *unit = unit.clone().with_added_by(Some(agent.clone()));
        }
    }
    let agents = body
        .agents()
        .iter()
        .map(|one| {
            if before.agents().iter().any(|old| old.id == one.id) {
                one.clone()
            } else {
                one.clone().with_added_by(Some(agent.clone()))
            }
        })
        .collect();
    *body = body.clone().with_agents(agents);
}
