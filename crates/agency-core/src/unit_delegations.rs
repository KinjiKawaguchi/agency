//! The root's side of a unit's own key (agency#684): the org's sequencer key, the delegations, and this node's own
//! suspension of one. Each change of the definition is a version the root key signs.
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs::{amend, is_root, load};
use agency_proto::org::{OrgDefinition, SignedOrg};
use agency_proto::unit_keys::Delegation;
use agency_proto::Id;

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
    match &written {
        // A key that cannot be removed now stays: it names nothing, and the next set tries the key it names.
        Ok(_) => {
            if let Some(old) = replaced {
                let _ = keys.remove(org, &old);
            }
        }
        Err(_) => {
            let _ = keys.remove(org, &key);
        }
    }
    written
}

/// Gives the key in `delegation` its unit, or changes the delegation that unit has.
pub fn set_delegation(node: &Node, org: &Id, delegation: Delegation) -> Result<SignedOrg> {
    amend(node, org, |body| {
        if body.root.sequencer.is_none() {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!(
                    "org {org} has no sequencer key: run `agency sequencer-key set {org}` first"
                ),
            ));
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

/// Takes the delegation of `unit` away: its key signs nothing from this version on.
pub fn remove_delegation(node: &Node, org: &Id, unit: &Id) -> Result<SignedOrg> {
    amend(node, org, |body| {
        if body.root.delegations.iter().all(|one| &one.unit != unit) {
            return Err(Error::new(
                ErrorKind::NotFound,
                format!("unit {unit} of org {org} has no key of its own"),
            ));
        }
        body.root.delegations.retain(|one| &one.unit != unit);
        Ok(())
    })
}

/// Stops (or starts again) marking what the key of `unit` signs, on this node only and with no version: for a key
/// the owner fears is lost, until the delegation is removed or set anew.
pub fn suspend(node: &Node, org: &Id, unit: &Id, is_suspended: bool) -> Result<()> {
    let current = root_only(node, org)?;
    if is_suspended
        && current
            .body
            .root
            .delegations
            .iter()
            .all(|one| &one.unit != unit)
    {
        return Err(Error::new(
            ErrorKind::NotFound,
            format!("unit {unit} of org {org} has no key of its own"),
        ));
    }
    node.store().set_unit_key_suspended(org, unit, is_suspended)
}

fn root_only(node: &Node, org: &Id) -> Result<SignedOrg> {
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
    Ok(())
}
