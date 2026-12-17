//! Taking back (docs/protocol.md, "An agent-held delegation"): the definition the root key signs to return what a
//! delegation may change to an earlier version. Pure: a definition, an earlier one and a delegation in, a definition out.
use super::change::{holders, reach, removed, without, Reach};
use super::{delegation_of, AgentDelegation};
use crate::ids::Id;
use crate::org::{OrgDefinition, Person, SignedOrg};
use crate::unit_keys::subtree;
use std::collections::HashSet;

/// What `d` reaches in `base` and in `earlier` together: a unit, agent or external party the holder added since, and one
/// it removed since, are both in it.
fn reach_in_both(
    base: &OrgDefinition,
    earlier: &OrgDefinition,
    since: &[SignedOrg],
    d: &AgentDelegation,
) -> Reach {
    let then_d = relisted(d, &d.unit, earlier, since, base);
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

/// The ids the lists of `kept` lost to a removal that a version in `since` made and that the key of `taken`, or of a
/// unit below it, signed: the ids that the delegation of `kept`'s unit, with the same agent and key, named right before
/// that version, and that no version after it has again. A version the root signed takes nothing out of a list that a
/// take-back puts back: what the root narrowed and then removed stays out, and so does what the root added again and
/// removed after the holder's removal. A version whose number does not follow the one before it in `since` leaves
/// unknown what happened in between, so nothing lost before it is put back.
fn lost(kept: &AgentDelegation, taken: &Id, earlier: &OrgDefinition, since: &[SignedOrg]) -> Reach {
    let mut lost = Reach::default();
    let befores = std::iter::once(earlier).chain(since.iter().map(|one| &one.body));
    for (before, after) in befores.zip(since) {
        if before.version.checked_add(1) != Some(after.body.version) {
            lost = Reach::default();
            continue;
        }
        lost = absent_from(lost, &after.body);
        let Some(signer) = after.unit.as_ref() else {
            continue;
        };
        let Some(then) = delegation_of(before, &kept.unit) else {
            continue;
        };
        let is_same = then.agent == kept.agent && then.public_key == kept.public_key;
        if !is_same || !subtree(before, taken).contains(signer) {
            continue;
        }
        let gone = removed(before, &after.body);
        let named = |list: &[Id], gone: &HashSet<Id>| {
            list.iter()
                .filter(|one| gone.contains(*one))
                .cloned()
                .collect::<Vec<_>>()
        };
        lost.units.extend(named(&then.units, &gone.units));
        lost.agents.extend(named(&then.agents, &gone.agents));
        lost.externals
            .extend(named(&then.externals, &gone.externals));
    }
    lost
}

/// `lost` without the ids `definition` has: an id present again is no longer lost, and only a removal after this
/// version loses it again.
fn absent_from(lost: Reach, definition: &OrgDefinition) -> Reach {
    let keep = |ids: HashSet<Id>, present: HashSet<&Id>| -> HashSet<Id> {
        ids.into_iter()
            .filter(|one| !present.contains(one))
            .collect()
    };
    Reach {
        units: keep(
            lost.units,
            definition.units.iter().map(|one| &one.id).collect(),
        ),
        agents: keep(
            lost.agents,
            definition.agents().iter().map(|one| &one.id).collect(),
        ),
        externals: keep(
            lost.externals,
            definition.externals.iter().map(|one| &one.id).collect(),
        ),
    }
}

/// `kept` with the ids put back in its lists that the same unit's delegation in `earlier` named, that `base` no longer
/// has, and that the list lost to a removal the take-back of `taken` undoes (`lost`).
fn relisted(
    kept: &AgentDelegation,
    taken: &Id,
    earlier: &OrgDefinition,
    since: &[SignedOrg],
    base: &OrgDefinition,
) -> AgentDelegation {
    let Some(then) = delegation_of(earlier, &kept.unit) else {
        return kept.clone();
    };
    let gone = removed(earlier, base);
    let lost = lost(kept, taken, earlier, since);
    let back = |now: &[Id], then: &[Id], gone: &HashSet<Id>, lost: &HashSet<Id>| -> Vec<Id> {
        let extra = then
            .iter()
            .filter(|one| gone.contains(*one) && lost.contains(*one) && !now.contains(one));
        now.iter().chain(extra).cloned().collect()
    };
    let mut one = kept.clone();
    one.units = back(&kept.units, &then.units, &gone.units, &lost.units);
    one.agents = back(&kept.agents, &then.agents, &gone.agents, &lost.agents);
    one.externals = back(
        &kept.externals,
        &then.externals,
        &gone.externals,
        &lost.externals,
    );
    one
}

/// `base` with everything `d` may change set to what `earlier` had: the units, agents and external parties in reach, and
/// the seats and the people (the owner apart) placed in them or in the unit, and the delegations below the unit. What
/// the delegation never changes is `base`'s: the holder, the owner, the keys revoked and the delegation itself, whose lists
/// name again what a version of this key, or of a key below it, removed since while they named it, and the take-back
/// brings back. `since` is the versions after `earlier` up to `base`, in order. The ids of retired agents that the
/// restored definition has again are not retired.
pub fn taken_back(
    base: OrgDefinition,
    earlier: &OrgDefinition,
    since: &[SignedOrg],
    d: &AgentDelegation,
) -> OrgDefinition {
    let mut reach = reach_in_both(&base, earlier, since, d);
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
    relist_restored(restored, earlier, since, &base, (&d.unit, &below))
}

/// `restored` with the delegations it keeps from `base` (the unit's own, those above it and those beside it) naming
/// again what their delegation in `earlier` named, lost to a removal the take-back of `taken` undoes, and the take-back
/// brought back: restoring the ids restores their place in the reach. An id named again that the take-back did not
/// bring back is left out.
fn relist_restored(
    restored: OrgDefinition,
    earlier: &OrgDefinition,
    since: &[SignedOrg],
    base: &OrgDefinition,
    (taken, below): (&Id, &HashSet<Id>),
) -> OrgDefinition {
    let delegations = restored
        .root
        .agent_delegations
        .iter()
        .map(|one| {
            if below.contains(&one.unit) {
                one.clone()
            } else {
                relisted(one, taken, earlier, since, base)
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
