//! On the node an agent runs from (agency#2024): the changes below the unit an agent's key is delegated, signed with the
//! key the agent holds in a file and sent to the root's node, which marks them, or holds them for its owner when they
//! arm (a person, a device or a delegation) or go past a limit. Besides the shape of the subtree, a version of the key
//! sets the weekly budgets and the targets of the units below (`UnitFigures`), which the root's node marks while the
//! subtree's budgets stay within the delegation's ceiling (docs/protocol.md, "An agent-held delegation").
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::reorganize::{self, Reorganization};
use crate::targets::{drop_target, put_target, TargetChange};
use crate::unit_changes::{send, Sent};
use agency_proto::agent_unit_keys::{delegation_of, without_removed, AgentDelegation};
use agency_proto::org::MAX_WEEKLY_BUDGET_USD;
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
    let made = |body: &mut OrgDefinition| reorganize::apply(body, change);
    send(node, org, |current| {
        let at = node.now_text();
        signed(current, &at, unit, agent, key, note.clone(), &made)
    })
    .await
}

/// The weekly budgets and the targets of units below a delegated unit, set in one version: each budget is whole US
/// dollars, or `None` to take it away.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UnitFigures {
    pub budgets: Vec<(Id, Option<u32>)>,
    pub targets: Vec<TargetChange>,
}

impl UnitFigures {
    pub fn is_empty(&self) -> bool {
        self.budgets.is_empty() && self.targets.is_empty()
    }

    /// Makes every figure in `body`, all or nothing: a unit named twice for its budget, a budget above the most a plan
    /// states, a budget or a target it already has, or a target that is not there to take out, refuses them all.
    fn apply(&self, body: &mut OrgDefinition) -> Result<()> {
        let mut named = std::collections::BTreeSet::new();
        for (unit, budget) in &self.budgets {
            if !named.insert(unit) {
                return Err(Error::bad_request(format!("unit {unit} is named twice")));
            }
            if budget.is_some_and(|usd| usd > MAX_WEEKLY_BUDGET_USD) {
                return Err(Error::bad_request(format!(
                    "a weekly budget is at most {MAX_WEEKLY_BUDGET_USD} USD"
                )));
            }
            crate::unit_budget_changes::apply(body, unit, *budget)?;
        }
        for change in &self.targets {
            match change {
                TargetChange::Set { unit, target } => put_target(body, unit, target.clone())?,
                TargetChange::Clear { unit, kpi } => drop_target(body, unit, kpi)?,
            }
        }
        Ok(())
    }
}

/// Sets `figures` below `unit` of `org` as one version signed by the key of `agent`, as `apply_as_agent` does with a
/// change of shape. The root's node refuses a raise that takes the subtree's budgets past the delegation's ceiling.
pub async fn set_figures_as_agent(
    node: &Node,
    org: &Id,
    unit: &Id,
    agent: &Id,
    key: &AccountKey,
    note: Option<String>,
    figures: &UnitFigures,
) -> Result<Sent> {
    if figures.is_empty() {
        return Err(Error::bad_request("no budget or target to set"));
    }
    let made = |body: &mut OrgDefinition| figures.apply(body);
    send(node, org, |current| {
        let at = node.now_text();
        signed(current, &at, unit, agent, key, note.clone(), &made)
    })
    .await
}

/// The next version of `current` with `made` applied, signed by `key` as the holder of the delegation of `unit`. What the
/// change adds is written as the agent's own (`addedBy`), which is what lets it change that later, and what it removes
/// is taken out of the delegations' lists that name it.
fn signed(
    current: &SignedOrg,
    at: &str,
    unit: &Id,
    agent: &Id,
    key: &AccountKey,
    note: Option<String>,
    made: &dyn Fn(&mut OrgDefinition) -> Result<()>,
) -> Result<SignedOrg> {
    holds(&current.body, unit, agent, key)?;
    let mut body = OrgDefinition::successor_of(current, at.to_owned());
    made(&mut body)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::org::Root;

    fn id(raw: &str) -> Id {
        Id::parse(raw).unwrap()
    }

    fn org() -> OrgDefinition {
        let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
        OrgDefinition::new(
            id("acme"),
            "Acme".into(),
            root,
            "2026-11-01T00:00:00Z".into(),
        )
    }

    fn refusal_of(budget: u32) -> String {
        let figures = UnitFigures {
            budgets: vec![(id("app"), Some(budget))],
            targets: vec![],
        };
        figures.apply(&mut org()).unwrap_err().message
    }

    #[test]
    fn a_budget_above_the_most_a_plan_states_is_refused_and_the_most_itself_is_not() {
        let above = format!("a weekly budget is at most {MAX_WEEKLY_BUDGET_USD} USD");
        assert_eq!(refusal_of(MAX_WEEKLY_BUDGET_USD + 1), above);
        assert_ne!(
            refusal_of(MAX_WEEKLY_BUDGET_USD),
            above,
            "the most a plan states is a budget it may have (this org has no unit to give it to)"
        );
    }
}
