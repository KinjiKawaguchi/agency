//! Taking back (docs/protocol.md, "An agent-held delegation"): the definition the root key signs to return what a
//! delegation may change to an earlier version. Pure: a definition, an earlier one and a delegation in, a definition out.
use super::change::{holders, reach, removed, without, Reach};
use super::{delegation_of, AgentDelegation};
use crate::ids::Id;
use crate::org::{OrgDefinition, Person};
use crate::unit_keys::subtree;
use std::collections::HashSet;

/// What `d` reaches in `base` and in `earlier` together: a unit, agent or external party the holder added since, and one
/// it removed since, are both in it.
fn reach_in_both(base: &OrgDefinition, earlier: &OrgDefinition, d: &AgentDelegation) -> Reach {
    let then_d = relisted(d, earlier, base);
    let (now, then) = (
        reach(base, d, &holders(base, d)),
        reach(earlier, &then_d, &holders(earlier, &then_d)),
    );
    Reach {
        units: now.units.union(&then.units).cloned().collect(),
        agents: now.agents.union(&then.agents).cloned().collect(),
        externals: now.externals.union(&then.externals).cloned().collect(),
    }
}

/// `d` with the ids put back in its lists that the same unit's delegation in `earlier` named and that `base` no longer
/// has: what a version removed since, and took out of the list in the same step, is in the reach of the take-back.
fn relisted(d: &AgentDelegation, earlier: &OrgDefinition, base: &OrgDefinition) -> AgentDelegation {
    let Some(then) = delegation_of(earlier, &d.unit) else {
        return d.clone();
    };
    let gone = removed(earlier, base);
    let back = |now: &[Id], then: &[Id], gone: &HashSet<Id>| -> Vec<Id> {
        let extra = then
            .iter()
            .filter(|one| gone.contains(*one) && !now.contains(one));
        now.iter().chain(extra).cloned().collect()
    };
    let mut one = d.clone();
    one.units = back(&d.units, &then.units, &gone.units);
    one.agents = back(&d.agents, &then.agents, &gone.agents);
    one.externals = back(&d.externals, &then.externals, &gone.externals);
    one
}

/// `base` with everything `d` may change set to what `earlier` had: the units, agents and external parties in reach, and
/// the seats and the people (the owner apart) placed in them or in the unit, and the delegations below the unit. What
/// the delegation never changes is `base`'s: the holder, the owner, the keys revoked and the delegation itself, whose lists
/// name again what a removal since took out of them and the take-back brings back. The ids of retired agents that the restored
/// definition has again are not retired.
pub fn taken_back(
    base: OrgDefinition,
    earlier: &OrgDefinition,
    d: &AgentDelegation,
) -> OrgDefinition {
    let mut reach = reach_in_both(&base, earlier, d);
    reach.agents.remove(&d.agent);
    let places: HashSet<&Id> = reach.units.iter().chain([&d.unit]).collect();
    let owner = base.root.account.clone();
    let is_placed = |unit: &Option<Id>| unit.as_ref().is_some_and(|unit| places.contains(unit));
    let is_replaced = |person: &Person| person.account != owner && is_placed(&person.unit);
    let mut restored = base.clone();
    restored.units.retain(|one| !reach.units.contains(&one.id));
    restored.units.extend(
        earlier
            .units
            .iter()
            .filter(|one| reach.units.contains(&one.id))
            .cloned(),
    );
    restored
        .agents
        .retain(|one| !reach.agents.contains(&one.id));
    restored.agents.extend(
        earlier
            .agents
            .iter()
            .filter(|one| reach.agents.contains(&one.id))
            .cloned(),
    );
    restored
        .externals
        .retain(|one| !reach.externals.contains(&one.id));
    restored.externals.extend(
        earlier
            .externals
            .iter()
            .filter(|one| reach.externals.contains(&one.id))
            .cloned(),
    );
    restored.seats.retain(|one| !is_placed(&one.unit));
    restored.seats.extend(
        earlier
            .seats
            .iter()
            .filter(|one| is_placed(&one.unit))
            .cloned(),
    );
    restored.people.retain(|one| !is_replaced(one));
    restored.people.extend(
        earlier
            .people
            .iter()
            .filter(|one| is_replaced(one))
            .cloned(),
    );
    let mut below = subtree(&base, &d.unit);
    below.extend(subtree(earlier, &d.unit));
    below.remove(&d.unit);
    restored
        .root
        .agent_delegations
        .retain(|one| !below.contains(&one.unit));
    restored.root.agent_delegations.extend(
        earlier
            .root
            .agent_delegations
            .iter()
            .filter(|one| below.contains(&one.unit))
            .cloned(),
    );
    let present: HashSet<&Id> = restored.agents.iter().map(|one| &one.id).collect();
    restored.retired_agents.retain(|id| !present.contains(id));
    relist_restored(restored, earlier, &base, &below)
}

/// `restored` with the delegations it keeps from `base` (the unit's own, those above it and those beside it) naming
/// again what their delegation in `earlier` named and the take-back brought back: the lists lost those ids when they
/// were removed, so restoring the ids restores their place in the reach. An id named again that the take-back did not
/// bring back is left out.
fn relist_restored(
    restored: OrgDefinition,
    earlier: &OrgDefinition,
    base: &OrgDefinition,
    below: &HashSet<Id>,
) -> OrgDefinition {
    let delegations = restored
        .root
        .agent_delegations
        .iter()
        .map(|one| {
            if below.contains(&one.unit) {
                one.clone()
            } else {
                relisted(one, earlier, base)
            }
        })
        .collect();
    let mut kept = restored;
    kept.root.agent_delegations = delegations;
    let absent = Reach {
        units: absent(
            kept.units.iter().map(|one| &one.id),
            earlier.units.iter().chain(&base.units).map(|one| &one.id),
        ),
        agents: absent(
            kept.agents.iter().map(|one| &one.id),
            earlier.agents.iter().chain(&base.agents).map(|one| &one.id),
        ),
        externals: absent(
            kept.externals.iter().map(|one| &one.id),
            earlier
                .externals
                .iter()
                .chain(&base.externals)
                .map(|one| &one.id),
        ),
    };
    kept.root.agent_delegations = kept
        .root
        .agent_delegations
        .iter()
        .map(|one| without(one, &absent))
        .collect();
    kept
}

/// The ids of `known` that `present` does not have.
fn absent<'a>(
    present: impl Iterator<Item = &'a Id>,
    known: impl Iterator<Item = &'a Id>,
) -> HashSet<Id> {
    let present: HashSet<&Id> = present.collect();
    known
        .filter(|one| !present.contains(one))
        .cloned()
        .collect()
}
