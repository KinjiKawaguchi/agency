//! The root's side of a unit's own key (agency#684): the org's sequencer key, the delegations, and this node's own
//! suspension of one. Each change of the definition is a version the root key signs.
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs::{amend, is_root, load};
use crate::ports::SuspendedKey;
use agency_proto::agent_unit_keys::{delegation_of, AgentDelegation};
use agency_proto::org::{OrgDefinition, SignedOrg};
use agency_proto::unit_keys::{subtree, Delegation};
use agency_proto::{Id, PublicKey};

/// Makes a new sequencer key on this node and names it in a version: the key the root's node marks unit-signed
/// versions with from then on. The key named before is removed once the new version is written, and the new key is
/// removed when the version is not, so that this node keeps only the key a version names.
pub fn set_sequencer_key(node: &Node, org: &Id) -> Result<SignedOrg> {
    root_only(node, org)?;
    let keys = node.sequencer_keys();
    let key = keys
        .create(org)
        .map_err(|reason| Error::new(ErrorKind::Conflict, reason))?;
    let mut replaced = None;
    let written = amend(node, org, |body| {
        replaced = body.root.sequencer.replace(key.clone());
        Ok(())
    });
    // What to remove is decided by what the version this node holds names, not by whether `amend` answered Ok: it can
    // fail after it published (a team it told of its removal could not be reached), and then the version names the
    // new key. A version that cannot be read says nothing, and nothing is removed.
    if let Ok(current) = load(node, org) {
        for unnamed in unnamed_keys([Some(key), replaced], current.body.root.sequencer.as_ref()) {
            // A key that cannot be removed now stays: it names nothing, and the next set tries the key it names.
            let _ = keys.remove(org, &unnamed);
        }
    }
    written
}

/// Of the `candidates` (the key just made and the one it replaced), the ones the version names no more.
fn unnamed_keys(candidates: [Option<PublicKey>; 2], named: Option<&PublicKey>) -> Vec<PublicKey> {
    candidates
        .into_iter()
        .flatten()
        .filter(|key| Some(key) != named)
        .collect()
}

/// The refusal of a unit's key in an org with no sequencer key yet, naming the command that makes one.
fn no_sequencer_key(org: &Id) -> Error {
    Error::new(
        ErrorKind::Conflict,
        format!("org {org} has no sequencer key: run `agency sequencer-key-set --org {org}` first"),
    )
}

/// Gives the key in `delegation` its unit, or changes the delegation that unit has.
pub fn set_delegation(node: &Node, org: &Id, delegation: Delegation) -> Result<SignedOrg> {
    amend(node, org, |body| {
        if body.root.sequencer.is_none() {
            return Err(no_sequencer_key(org));
        }
        let mut delegations: Vec<Delegation> = body
            .root
            .delegations
            .iter()
            .filter(|one| one.unit != delegation.unit)
            .cloned()
            .collect();
        delegations.push(delegation);
        body.root.delegations = delegations;
        Ok(())
    })
}

/// Delegates a unit to an agent's key, in a version the root key signs: the agent holds the key where it runs and signs
/// the versions that change only the staffing of the unit. A unit has one delegation, a person's or an agent's: setting
/// this one replaces an agent's delegation of the unit and refuses a unit a person's key holds.
pub fn set_agent_delegation(
    node: &Node,
    org: &Id,
    delegation: AgentDelegation,
) -> Result<SignedOrg> {
    amend(node, org, |body| {
        if body.root.sequencer.is_none() {
            return Err(no_sequencer_key(org));
        }
        if body
            .root
            .delegations
            .iter()
            .any(|one| one.unit == delegation.unit)
        {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("unit {} is held by a person's key already", delegation.unit),
            ));
        }
        let mut delegations: Vec<AgentDelegation> = body
            .root
            .agent_delegations
            .iter()
            .filter(|one| one.unit != delegation.unit)
            .cloned()
            .collect();
        delegations.push(delegation);
        body.root.agent_delegations = delegations;
        Ok(())
    })
}

/// Takes the delegation of `unit` away, a person's or an agent's: its key signs nothing from this version on, and an
/// agent's takes with it the delegations handed on from it, which are valid only while it is.
pub fn remove_delegation(node: &Node, org: &Id, unit: &Id) -> Result<SignedOrg> {
    amend(node, org, |body| {
        let is_persons = body.root.delegations.iter().any(|one| &one.unit == unit);
        if is_persons {
            body.root.delegations.retain(|one| &one.unit != unit);
            return Ok(());
        }
        if delegation_of(body, unit).is_none() {
            return Err(Error::new(
                ErrorKind::NotFound,
                format!("unit {unit} of org {org} has no key of its own"),
            ));
        }
        body.root.agent_delegations = without_chain(&body.root.agent_delegations, unit);
        Ok(())
    })
}

/// `delegations` without the one of `unit` and every one handed on from it, below it and below those.
fn without_chain(delegations: &[AgentDelegation], unit: &Id) -> Vec<AgentDelegation> {
    let gone = chain(delegations, unit);
    delegations
        .iter()
        .filter(|one| !gone.contains(&&one.unit))
        .cloned()
        .collect()
}

/// The units a removal affects, starting with the unit whose delegation ends.
pub(crate) fn chain<'a>(delegations: &'a [AgentDelegation], unit: &'a Id) -> Vec<&'a Id> {
    let mut gone: Vec<&Id> = vec![unit];
    loop {
        let more: Vec<&Id> = delegations
            .iter()
            .filter(|one| !gone.contains(&&one.unit))
            .filter(|one| {
                one.under
                    .as_ref()
                    .is_some_and(|under| gone.contains(&under))
            })
            .map(|one| &one.unit)
            .collect();
        if more.is_empty() {
            break;
        }
        gone.extend(more);
    }
    gone
}

/// The ids of every unit below `unit` and every agent in it and below, each in a fixed order: a listed reach as wide as
/// the subtree is now. A delegation of the whole subtree (`with_whole_subtree`) names none of them, and follows the
/// subtree as it changes.
pub fn whole_unit(definition: &OrgDefinition, unit: &Id) -> (Vec<Id>, Vec<Id>) {
    let inside = subtree(definition, unit);
    let mut units: Vec<Id> = inside.iter().filter(|one| *one != unit).cloned().collect();
    let mut agents: Vec<Id> = definition
        .agents()
        .iter()
        .filter(|agent| agent.unit.as_ref().is_some_and(|one| inside.contains(one)))
        .map(|agent| agent.id.clone())
        .collect();
    units.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    agents.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    (units, agents)
}

/// The key `definition` gives `unit`, a person's or an agent's.
fn key_of<'a>(definition: &'a OrgDefinition, unit: &Id) -> Option<&'a PublicKey> {
    let persons = definition.root.delegations.iter();
    persons
        .filter(|one| &one.unit == unit)
        .map(|one| &one.public_key)
        .next()
        .or_else(|| delegation_of(definition, unit).map(|one| &one.public_key))
}

/// The unit whose suspended key keeps this node from marking what the key of `unit` signs, if one does: `unit` itself,
/// or a unit its delegation is handed on from, since a delegation is valid only while every one above it is.
pub fn suspended_by(node: &Node, definition: &OrgDefinition, unit: &Id) -> Result<Option<Id>> {
    let suspended = node.store().suspended_unit_keys(&definition.org)?;
    let above = |one: &&Id| delegation_of(definition, one).and_then(|held| held.under.as_ref());
    // A definition's chains have no loop (`validate`); the count of its delegations bounds the walk all the same.
    let most = definition.root.agent_delegations.len() + 1;
    let mut chain = std::iter::successors(Some(unit), above).take(most);
    let is_suspended = |one: &&Id| {
        key_of(definition, one).is_some_and(|key| suspended.iter().any(|kept| kept.is_of(one, key)))
    };
    Ok(chain.find(is_suspended).cloned())
}

/// Stops (or starts again) marking what the key of `unit` signs, on this node only and with no version, for a key the
/// owner fears is lost. The suspension is the key's: a new key of the unit is marked, and the same key stays suspended
/// where it is named again. Starting again is for the key the unit has now, or, for a unit with none, for every key.
pub fn suspend(node: &Node, org: &Id, unit: &Id, is_suspended: bool) -> Result<()> {
    let current = root_only(node, org)?;
    let key = key_of(&current.body, unit);
    let store = node.store();
    if !is_suspended {
        for kept in store.suspended_unit_keys(org)? {
            if &kept.unit == unit && key.is_none_or(|key| kept.is_of(unit, key)) {
                store.set_unit_key_suspended(org, &kept, false)?;
            }
        }
        return Ok(());
    }
    let key = key.ok_or_else(|| {
        Error::new(
            ErrorKind::NotFound,
            format!("unit {unit} of org {org} has no key of its own"),
        )
    })?;
    store.set_unit_key_suspended(org, &SuspendedKey::new(unit.clone(), key.clone()), true)
}

/// What became of an agent-held delegation whose key is the one a grant revoked.
#[derive(Debug, PartialEq, Eq)]
pub struct HeldKey {
    pub org: Id,
    pub unit: Id,
    pub agent: Id,
    /// Whether this node, the root's, now marks no version of the key: otherwise the delegation goes on until the root's
    /// node suspends or removes it.
    pub is_suspended: bool,
}

/// Suspends, on this node when it is the root's, every agent-held delegation of an org it holds whose key is `key`: the
/// key of a grant that was revoked is lost or feared lost, and the grant is the node's own and ends nothing in the org.
pub fn suspend_delegations_of_key(node: &Node, key: &PublicKey) -> Result<Vec<HeldKey>> {
    let mut held = vec![];
    for doc in node.store().read_orgs()? {
        for delegation in doc
            .body
            .root
            .agent_delegations
            .iter()
            .filter(|one| &one.public_key == key)
        {
            let is_suspended = is_root(node, &doc);
            if is_suspended {
                let suspension = SuspendedKey::new(delegation.unit.clone(), key.clone());
                node.store()
                    .set_unit_key_suspended(&doc.body.org, &suspension, true)?;
            }
            held.push(HeldKey {
                org: doc.body.org.clone(),
                unit: delegation.unit.clone(),
                agent: delegation.agent.clone(),
                is_suspended,
            });
        }
    }
    Ok(held)
}

pub(crate) fn root_only(node: &Node, org: &Id) -> Result<SignedOrg> {
    let current = load(node, org)?;
    if !is_root(node, &current) {
        return Err(Error::new(
            ErrorKind::Forbidden,
            format!("this node does not hold the root key of org {org}"),
        ));
    }
    Ok(current)
}

/// A change that removes the unit or the member a delegation names is refused with the delegation to remove first,
/// rather than with the rule's words: the root removes a key on purpose, never as a side effect.
pub(crate) fn refuse_removing_delegated(body: &OrgDefinition) -> Result<()> {
    let org = &body.org;
    for delegation in &body.root.delegations {
        let has_unit = body.units().any(|one| one.id == delegation.unit);
        let has_person = body.people.iter().any(|one| one.id == delegation.account);
        if !has_unit || !has_person {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!(
                    "unit {} of org {org} is delegated to {}: run `agency unit-key-remove --org {org} --unit {}` first",
                    delegation.unit, delegation.account, delegation.unit
                ),
            ));
        }
    }
    for delegation in &body.root.agent_delegations {
        let has_unit = body.units().any(|one| one.id == delegation.unit);
        let has_agent = body.agents().iter().any(|one| one.id == delegation.agent);
        if !has_unit || !has_agent {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!(
                    "unit {} of org {org} is delegated to the agent {}: run `agency unit-key-remove --org {org} --unit {}` first",
                    delegation.unit, delegation.agent, delegation.unit
                ),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::AccountKey;

    #[test]
    fn only_the_key_no_version_names_is_removed() {
        let (old, new) = (
            AccountKey::generate().public(),
            AccountKey::generate().public(),
        );
        assert_eq!(
            unnamed_keys([Some(new.clone()), Some(old.clone())], Some(&new)),
            std::slice::from_ref(&old),
            "the version names the new key (written, or failed after it was published): the old one goes"
        );
        assert_eq!(
            unnamed_keys([Some(new.clone()), Some(old.clone())], Some(&old)),
            std::slice::from_ref(&new),
            "the version still names the old key (nothing was published): the new one goes"
        );
        assert_eq!(
            unnamed_keys([Some(new.clone()), None], Some(&new)),
            Vec::<PublicKey>::new(),
            "a first key that the version names stays"
        );
        assert_eq!(
            unnamed_keys([Some(new.clone()), None], None),
            [new],
            "a key made for a version that names none goes"
        );
    }
}
