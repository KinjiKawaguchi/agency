//! A unit's own key (agency#684): the root delegates a unit to its head's key, and that key signs the versions that
//! change only what is below the unit, without the root each time. The root's node marks each such version's place
//! in the chain with the org's sequencer key, so the chain still has one writer per version number. The delegations
//! and the sequencer key are under `root`: only the root key sets them, and a finished recovery clears the
//! delegations and moves the sequencer key.
use crate::canonical::canonical_of;
use crate::ids::Id;
use crate::keys::{AccountKey, PublicKey};
use crate::org::{OrgDefinition, SignedOrg, Succession};
use crate::org_units::{MAX_AGENTS, MAX_UNITS};
use crate::signed::{Kind, Sequence};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use ts_rs::TS;

/// A unit whose changes below it a member signs with a key of their own, with how much the subtree may hold.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Delegation {
    pub unit: Id,
    /// The account of the person who holds the key: a member of the org, never an agent or a node account.
    pub account: Id,
    pub public_key: PublicKey,
    /// The most units below `unit` a version this key signs may have.
    pub units: u32,
    /// The most agents in the subtree (in `unit` or below) a version this key signs may have.
    pub agents: u32,
}

/// The unit and every unit below it, in `definition`.
pub fn subtree(definition: &OrgDefinition, unit: &Id) -> HashSet<Id> {
    let mut found: HashSet<Id> = HashSet::from([unit.clone()]);
    loop {
        let more: Vec<Id> = definition
            .units()
            .filter(|one| !found.contains(&one.id))
            .filter(|one| {
                one.parent
                    .as_ref()
                    .is_some_and(|parent| found.contains(parent))
            })
            .map(|one| one.id)
            .collect();
        if more.is_empty() {
            return found;
        }
        found.extend(more);
    }
}

/// The rules of the delegations in a definition, which every version keeps: only in a definition written in units,
/// with a sequencer key; one per unit the org has; held by a person who is a member; each key used by nothing else
/// of the definition; no delegation inside another's subtree; quotas within the org's limits.
pub(crate) fn validate(definition: &OrgDefinition) -> Result<(), String> {
    are_sequencer_keys_apart(definition)?;
    let delegations = &definition.root.delegations;
    if delegations.is_empty() {
        return Ok(());
    }
    if !definition.is_in_units() {
        return Err("only a definition written in units delegates a unit".into());
    }
    if definition.root.sequencer.is_none() {
        return Err("a delegation needs the org's sequencer key".into());
    }
    let mut units = HashSet::new();
    let mut keys = other_keys(definition);
    keys.extend(
        definition
            .root
            .agent_delegations
            .iter()
            .map(|one| one.public_key.clone()),
    );
    for delegation in delegations {
        if !units.insert(&delegation.unit)
            || definition.units().all(|one| one.id != delegation.unit)
        {
            return Err(format!(
                "unit {} is delegated twice or is no unit of the org",
                delegation.unit
            ));
        }
        let is_a_person = definition
            .member(&delegation.account)
            .is_some_and(|person| !person.is_node());
        if !is_a_person {
            return Err(format!(
                "{} holds the key of unit {} and is no person of the org",
                delegation.account, delegation.unit
            ));
        }
        if !delegation.public_key.is_ed25519() || !keys.insert(delegation.public_key.clone()) {
            return Err(format!(
                "the key of unit {} is a key the definition has already",
                delegation.unit
            ));
        }
        if delegation.units as usize > MAX_UNITS || delegation.agents as usize > MAX_AGENTS {
            return Err(format!(
                "the quotas of unit {} are above the org's limits",
                delegation.unit
            ));
        }
    }
    for delegation in delegations {
        let inner = subtree(definition, &delegation.unit);
        let nested = delegations
            .iter()
            .find(|other| other.unit != delegation.unit && inner.contains(&other.unit));
        if let Some(other) = nested {
            return Err(format!(
                "unit {} is delegated inside unit {}'s delegated subtree",
                other.unit, delegation.unit
            ));
        }
    }
    Ok(())
}

/// The sequencer key, and the one a started recovery names, are kept on the root's node and used unattended, so each
/// is no other key of the definition: not a root, recovery, account, device or revoked key, nor each other.
fn are_sequencer_keys_apart(definition: &OrgDefinition) -> Result<(), String> {
    let root = &definition.root;
    let pending = root.pending.as_ref();
    let sequencers: Vec<&PublicKey> = root
        .sequencer
        .iter()
        .chain(pending.and_then(|one| one.sequencer.as_ref()))
        .collect();
    if sequencers.len() == 2 && sequencers[0] == sequencers[1] {
        return Err("a started recovery names the sequencer key the org has".into());
    }
    let people = definition.people.iter().flat_map(|person| {
        person
            .public_key
            .iter()
            .chain(person.devices.iter().map(|device| &device.public_key))
    });
    let others: HashSet<&PublicKey> = std::iter::once(&root.public_key)
        .chain(root.recovery.iter())
        .chain(
            pending
                .iter()
                .flat_map(|one| [&one.public_key, &one.recovery])
                .flatten(),
        )
        .chain(people)
        .chain(definition.revoked.iter())
        .chain(root.delegations.iter().map(|one| &one.public_key))
        .chain(root.agent_delegations.iter().map(|one| &one.public_key))
        .collect();
    if sequencers.iter().any(|key| others.contains(*key)) {
        return Err("a sequencer key is another key of the definition".into());
    }
    Ok(())
}

/// Every key of the definition but the delegations': a delegation's key is none of them.
pub(crate) fn other_keys(definition: &OrgDefinition) -> HashSet<PublicKey> {
    let root = &definition.root;
    let pending = root.pending.iter().flat_map(|one| {
        [&one.public_key, &one.recovery, &one.sequencer]
            .into_iter()
            .flatten()
    });
    let people = definition.people.iter().flat_map(|person| {
        person
            .public_key
            .iter()
            .chain(person.devices.iter().map(|device| &device.public_key))
    });
    std::iter::once(&root.public_key)
        .chain(root.recovery.iter())
        .chain(root.sequencer.iter())
        .chain(pending)
        .chain(people)
        .chain(definition.revoked.iter())
        .cloned()
        .collect()
}

/// The text the sequencer key signs to mark `doc`: the org, the version, and the version's digest without its mark.
/// The digest is what binds a mark to one document (it covers the body, `prev`, the signer, the unit and the unit's
/// signature); the org and the version are in it already, and are named only to make the text readable.
pub fn sequence_text(doc: &SignedOrg) -> Vec<u8> {
    let marked = serde_json::json!({
        "org": doc.body.org,
        "version": doc.body.version,
        "digest": doc.digest_without_sequence(),
    });
    Kind::OrgSequence.message(&canonical_of(&marked).unwrap_or_default())
}

/// `doc` marked with `sequencer`, the org's sequencer key.
pub fn mark(doc: SignedOrg, sequencer: &AccountKey) -> SignedOrg {
    let signature = sequencer.sign(&sequence_text(&doc));
    SignedOrg {
        sequence: Some(Sequence { signature }),
        ..doc
    }
}

/// Whether `next`, which names a unit, may follow `current`: no recovery waits; the delegation of that unit in
/// `current` names `next`'s signer and its key signed `next`; the sequencer key of `current` marked it; and it changes
/// only what is below the unit, within the quotas.
pub(crate) fn succession(current: &SignedOrg, next: &SignedOrg) -> Result<Succession, String> {
    let is_agents = next
        .unit
        .as_ref()
        .is_some_and(|unit| crate::agent_unit_keys::delegation_of(&current.body, unit).is_some());
    let unit = if is_agents {
        crate::agent_unit_keys::check_unmarked(current, next)?
    } else {
        check_unmarked(current, next)?
    };
    if !is_marked(&current.body, next) {
        return Err("a version signed by a unit's key is marked by the org's sequencer key".into());
    }
    Ok(if is_agents {
        Succession::AgentUnit { unit }
    } else {
        Succession::Unit { unit }
    })
}

/// Whether the sequencer key of `current` marked `next`.
pub fn is_marked(current: &OrgDefinition, next: &SignedOrg) -> bool {
    match (&current.root.sequencer, &next.sequence) {
        (Some(sequencer), Some(mark)) => sequencer.verify(&sequence_text(next), &mark.signature),
        _ => false,
    }
}

/// Every rule a version signed by a unit's key meets after `current`, but the mark (and the checks of any next
/// version: its number, `prev`, the shape and `validate`): what the root's node checks before it marks one, so that
/// it marks only a version it takes. Answers the unit.
pub fn check_unmarked(current: &SignedOrg, next: &SignedOrg) -> Result<Id, String> {
    let now = &current.body;
    let unit = next.unit.clone().ok_or("no unit")?;
    if now.root.pending.is_some() {
        return Err("no version signed by a unit's key is taken while a recovery waits".into());
    }
    let delegation = now
        .root
        .delegations
        .iter()
        .find(|one| one.unit == unit)
        .ok_or_else(|| format!("unit {unit} is not delegated"))?;
    // The delegation and the sequencer key are read from `current`. The allowlist below compares `root` too, so a
    // version that changes its own delegation is refused there as well: the two lines guard each other, and
    // neither is to go because of the other.
    if next.signer != delegation.account || !next.verify_unit(&delegation.public_key) {
        return Err(format!("not signed by the key of unit {unit}"));
    }
    // The root (its key, the recovery key and a recovery that waits, the sequencer key, the delegations, this one's
    // too) is the root key's alone. `residual` keeps it as well; this line refuses it first, by name, and is the one
    // the Kani harness of `proofs/unit_root.rs` holds, since the residual's hash sets are past what the verifier
    // finishes.
    if next.body.root != now.root {
        return Err(format!(
            "a version signed by the key of unit {unit} changes nothing of the root"
        ));
    }
    check_subtree_change(now, &next.body, &unit, delegation)?;
    Ok(unit)
}

/// What a version signed by `unit`'s key leaves as it was: `definition` with the parts that key may change cleared.
fn residual(definition: &OrgDefinition, unit: &Id) -> OrgDefinition {
    let inside = subtree(definition, unit);
    let is_below = |id: &Id| id != unit && inside.contains(id);
    let mut kept = definition.clone();
    kept.version = 0;
    kept.prev = None;
    kept.at = String::new();
    // Units below that are not teams may change in any way; a team unit below may only move within the subtree.
    kept.units_mut()
        .retain(|one| !(is_below(&one.id) && one.team.is_none()));
    // Its parent is written as the unit itself, which no unit outside the subtree has, so a team unit moved out (to
    // the top, or under a unit outside) differs here and is refused.
    for one in kept.units_mut().iter_mut().filter(|one| is_below(&one.id)) {
        one.parent = Some(unit.clone());
    }
    let agents: Vec<_> = kept
        .agents()
        .iter()
        .filter(|agent| !agent.unit.as_ref().is_some_and(|at| inside.contains(at)))
        .cloned()
        .collect();
    kept = kept.with_agents(agents);
    let people: Vec<_> = kept
        .people
        .iter()
        .cloned()
        .map(|person| match kept.unit_of(&person) {
            // Written as in the unit itself, which a person outside the subtree is not, so one moved out differs.
            Some(at) if inside.contains(&at) => kept.person_in(person, Some(unit.clone())),
            _ => person,
        })
        .collect();
    kept.people = people;
    kept
}

/// The targets of the units below `unit`, by unit: the root key alone sets them, so a unit's key keeps them as they
/// were, and removes no unit that has one (the residual leaves the units below that are not teams free).
fn targets_below(
    definition: &OrgDefinition,
    unit: &Id,
) -> std::collections::BTreeMap<Id, Vec<crate::target::Target>> {
    let inside = subtree(definition, unit);
    definition
        .units
        .iter()
        .filter(|one| &one.id != unit && inside.contains(&one.id) && !one.targets.is_empty())
        .map(|one| (one.id.clone(), one.targets.clone()))
        .collect()
}

/// Whether the current subtree already satisfies the checks on every unchanged head and the quotas.
/// A version that would have to repair something first needs a specific edit to judge.
pub fn check_current_subtree(now: &OrgDefinition, delegation: &Delegation) -> Result<(), String> {
    check_subtree_change(now, now, &delegation.unit, delegation)
}

/// The allowlist of a unit's key (agency#684): everything but the allowed parts below `unit` is as it was, the new
/// heads below are of the subtree, and the subtree keeps within the delegation's quotas.
fn check_subtree_change(
    now: &OrgDefinition,
    next: &OrgDefinition,
    unit: &Id,
    delegation: &Delegation,
) -> Result<(), String> {
    if residual(now, unit) != residual(next, unit) {
        return Err(format!(
            "a version signed by the key of unit {unit} changes only what is below that unit"
        ));
    }
    if targets_below(now, unit) != targets_below(next, unit) {
        return Err(format!(
            "a version signed by the key of unit {unit} changes no target, and removes no unit that has one"
        ));
    }
    let inside = subtree(next, unit);
    // A weekly budget is the root's to give: the key of a unit adds, changes, takes away or removes none, so the
    // budgets of the units in its subtree (by unit id, those that have one) are as they were. A unit it adds has none,
    // and one that has a budget is not removed. (The unit's own and a team unit's are held by `residual` first.)
    let budgets_below = |definition: &OrgDefinition| {
        let inside = subtree(definition, unit);
        let below = definition.units().filter(|one| inside.contains(&one.id));
        below
            .filter_map(|one| one.weekly_budget_usd.map(|usd| (one.id, usd)))
            .collect::<std::collections::BTreeMap<Id, u32>>()
    };
    if budgets_below(now) != budgets_below(next) {
        return Err(format!(
            "a version signed by the key of unit {unit} gives, changes or takes away no weekly budget below that unit"
        ));
    }
    let is_of_the_subtree = |id: &Id| {
        next.people.iter().any(|person| {
            &person.id == id && next.unit_of(person).is_some_and(|at| inside.contains(&at))
        }) || next.agents().iter().any(|agent| {
            &agent.id == id && agent.unit.as_ref().is_some_and(|at| inside.contains(at))
        })
    };
    let below: Vec<_> = next
        .units()
        .filter(|one| &one.id != unit && inside.contains(&one.id))
        .collect();
    // A team unit's head is frozen with it; a unit that is not a team is headed from within the subtree.
    if let Some(one) = below.iter().filter(|one| one.team.is_none()).find(|one| {
        one.head
            .as_ref()
            .is_some_and(|head| !is_of_the_subtree(head))
    }) {
        return Err(format!(
            "unit {} is headed by someone outside unit {unit}",
            one.id
        ));
    }
    let agents = next
        .agents()
        .iter()
        .filter(|agent| agent.unit.as_ref().is_some_and(|at| inside.contains(at)))
        .count();
    if below.len() > delegation.units as usize || agents > delegation.agents as usize {
        return Err(format!(
            "unit {unit}'s subtree would hold more than its key's quotas"
        ));
    }
    Ok(())
}
