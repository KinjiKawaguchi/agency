//! The rules of agent-held delegations in a definition, which every version keeps.
use super::change::{holders, reach};
use super::{AgentDelegation, MAX_DEPTH, MAX_REACH_IDS, MAX_RETIRED_AGENTS};
use crate::clock;
use crate::ids::Id;
use crate::org::OrgDefinition;
use crate::unit_keys::subtree;
use std::collections::HashSet;

pub(crate) fn validate(definition: &OrgDefinition) -> Result<(), String> {
    check_retired(definition)?;
    let delegations = &definition.root.agent_delegations;
    if delegations.is_empty() {
        return Ok(());
    }
    if !definition.is_in_units() || definition.root.sequencer.is_none() {
        return Err(
            "an agent-held delegation needs a definition in units and the sequencer key".into(),
        );
    }
    let mut keys = crate::unit_keys::other_keys(definition);
    keys.extend(
        definition
            .root
            .delegations
            .iter()
            .map(|one| one.public_key.clone()),
    );
    let mut units = HashSet::new();
    for d in delegations {
        check_one(definition, d)?;
        if !units.insert(&d.unit) {
            return Err(format!("unit {} is delegated twice", d.unit));
        }
        if !d.public_key.is_ed25519() || !keys.insert(d.public_key.clone()) {
            return Err(format!(
                "the key of unit {} is a key the definition has already",
                d.unit
            ));
        }
    }
    check_nesting(definition)
}

fn check_retired(definition: &OrgDefinition) -> Result<(), String> {
    let retired = &definition.retired_agents;
    let unique: HashSet<&Id> = retired.iter().collect();
    let is_current = definition
        .agents()
        .iter()
        .any(|agent| unique.contains(&agent.id));
    if retired.len() > MAX_RETIRED_AGENTS || unique.len() != retired.len() || is_current {
        return Err(
            "the retired agent ids are at most 500, each once, and none is an agent of the org"
                .into(),
        );
    }
    Ok(())
}

fn check_one(definition: &OrgDefinition, d: &AgentDelegation) -> Result<(), String> {
    let inside = subtree(definition, &d.unit);
    let in_subtree = |unit: &Option<Id>| unit.as_ref().is_some_and(|unit| inside.contains(unit));
    let holder_is_in = definition
        .agents()
        .iter()
        .any(|agent| agent.id == d.agent && in_subtree(&agent.unit));
    let holder_is_listed = d.whole_subtree || d.agents.contains(&d.agent);
    if !holder_is_in || !holder_is_listed {
        return Err(format!(
            "unit {} is delegated to an agent that is not in it",
            d.unit
        ));
    }
    let units_ok = d
        .units
        .iter()
        .all(|id| id != &d.unit && inside.contains(id));
    let agents_ok = d.agents.iter().all(|id| {
        definition
            .agents()
            .iter()
            .any(|agent| &agent.id == id && in_subtree(&agent.unit))
    });
    let externals_ok = d
        .externals
        .iter()
        .all(|id| definition.externals.iter().any(|one| &one.id == id));
    let reach_ids = d.units.len() + d.agents.len() + d.externals.len();
    let is_unique = |ids: &[Id]| ids.iter().collect::<HashSet<_>>().len() == ids.len();
    let lists_only_one_way = !d.whole_subtree || (d.units.is_empty() && d.agents.is_empty());
    if !units_ok
        || !agents_ok
        || !lists_only_one_way
        || !externals_ok
        || !is_unique(&d.units)
        || !is_unique(&d.agents)
        || !is_unique(&d.externals)
        || reach_ids > MAX_REACH_IDS
    {
        return Err(format!("the reach of unit {}'s delegation names what is not in its subtree, twice, too much, or a list beside the whole subtree", d.unit));
    }
    // No limit has an upper bound and none is required (the owner, 12/11): a limit that is set lets at least one
    // version through, and a day's limit is not under the hour's.
    let limits_ok = d.per_hour.is_none_or(|hour| hour >= 1)
        && d.per_day.is_none_or(|day| day >= d.per_hour.unwrap_or(1));
    let has_valid_end = d
        .until
        .as_deref()
        .is_none_or(|until| clock::parse(until).is_some());
    if !limits_ok || !has_valid_end {
        return Err(format!(
            "the limits or the end of unit {}'s delegation are not valid",
            d.unit
        ));
    }
    Ok(())
}

/// Delegations nest only by being handed on: `under` names the delegation above, the nearest one, and the one below
/// is within it (its holder and its reach, as this version reads it, in the reach above, its end and limits not past
/// it), at most `MAX_DEPTH` deep. A delegation with no `under` is inside none, and no person's delegation is inside or
/// around an agent's.
fn check_nesting(definition: &OrgDefinition) -> Result<(), String> {
    let delegations = &definition.root.agent_delegations;
    for d in delegations {
        let inside_of: Vec<&AgentDelegation> = delegations
            .iter()
            .filter(|other| {
                other.unit != d.unit && subtree(definition, &other.unit).contains(&d.unit)
            })
            .collect();
        let nearest = inside_of.iter().find(|other| {
            inside_of.iter().all(|third| {
                third.unit == other.unit || subtree(definition, &third.unit).contains(&other.unit)
            })
        });
        match (&d.under, nearest) {
            (None, None) => {}
            (Some(under), Some(parent)) if under == &parent.unit => {
                check_within(definition, d, parent)?
            }
            _ => {
                return Err(format!(
                "unit {}'s delegation is handed on from another that is not the nearest above it",
                d.unit
            ))
            }
        }
        if inside_of.len() >= MAX_DEPTH {
            return Err(format!(
                "unit {}'s delegation is handed on too deep",
                d.unit
            ));
        }
        let person_inside = definition.root.delegations.iter().any(|one| {
            subtree(definition, &d.unit).contains(&one.unit)
                || subtree(definition, &one.unit).contains(&d.unit)
        });
        if person_inside {
            return Err(format!(
                "unit {} is delegated to an agent inside or around a person's delegation",
                d.unit
            ));
        }
    }
    Ok(())
}

/// Whether a delegation that ends at `child` (or never) ends no later than one that ends at `parent` (or never).
fn ends_within(child: Option<&str>, parent: Option<&str>) -> bool {
    let Some(parent) = parent else {
        return true;
    };
    child.is_some_and(|child| clock::parse(child) <= clock::parse(parent))
}

/// Whether a limit of `child` (none counts as more than any) is not above the same limit of `parent`.
fn limit_within(child: Option<u32>, parent: Option<u32>) -> bool {
    let Some(parent) = parent else {
        return true;
    };
    child.is_some_and(|child| child <= parent)
}

fn check_within(
    definition: &OrgDefinition,
    d: &AgentDelegation,
    parent: &AgentDelegation,
) -> Result<(), String> {
    let above = reach(definition, parent, &holders(definition, parent));
    let own = reach(definition, d, &holders(definition, d));
    let is_within = own.units.is_subset(&above.units)
        && own.agents.is_subset(&above.agents)
        && own.externals.is_subset(&above.externals)
        && above.agents.contains(&d.agent)
        && ends_within(d.until.as_deref(), parent.until.as_deref())
        && d.weekly_budget_ceiling_usd <= parent.weekly_budget_ceiling_usd
        && limit_within(d.per_hour, parent.per_hour)
        && limit_within(d.per_day, parent.per_day)
        && limit_within(d.removals_per_version, parent.removals_per_version)
        && limit_within(d.removals_per_hour, parent.removals_per_hour);
    if !is_within {
        return Err(format!(
            "unit {}'s delegation is wider than the one it is handed on from",
            d.unit
        ));
    }
    Ok(())
}
