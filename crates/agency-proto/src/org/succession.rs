//! Who may sign the next version of an org, and what it may change.
use super::{OrgDefinition, Root, SignedOrg};
use crate::ids::Id;
use crate::keys::PublicKey;
use crate::signed::Kind;

/// Version 1: signed by the root key and well formed.
pub fn verify_genesis(doc: &SignedOrg) -> Result<(), String> {
    let body = &doc.body;
    // An org starts with departments and teams, and moves to units by a version the root signs once every node
    // of the org reads units (`unitShape`): a version 1 in units would reach nodes that were never checked.
    if body.is_in_units() {
        return Err("an org starts with departments and teams, and moves to units later".into());
    }
    if body.version != 1
        || doc.signer != body.root.account
        || !doc.verify(Kind::Org, &body.root.public_key)
    {
        return Err("the signature of version 1 does not match".into());
    }
    body.validate()
}

/// Who may sign the next version, and what it then may change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Succession {
    /// Signed by the root key: anything but the recovery key (which it may only add while there is
    /// none), and never a pending recovery, so it cancels one that waits.
    Root,
    /// Signed by the recovery key, starting a recovery: it only sets `root.pending`.
    RecoveryStart,
    /// Signed by the recovery key, finishing a recovery: it only applies `root.pending`. A node takes it
    /// only after holding the start for `RECOVERY_WAIT_SECONDS` by its own clock.
    RecoveryFinish,
    /// Signed by the key of `unit`'s delegation and marked by the sequencer key: it changes only what is below
    /// that unit (`unit_keys`).
    Unit { unit: Id },
    /// Signed by the key of an agent-held delegation of `unit` and marked by the sequencer key: it changes only
    /// what is in that delegation's reach, and no arming change (`agent_unit_keys`).
    AgentUnit { unit: Id },
}

/// Whether `next` is the next version of `now`: one version higher, linked to its fingerprint, signed
/// by the current root key or recovery key, and changing only what that key may change.
pub fn verify_successor(current: &SignedOrg, next: &SignedOrg) -> Result<Succession, String> {
    let (now, body) = (&current.body, &next.body);
    if body.org != now.org
        || body.version != now.version + 1
        || body.prev.as_deref() != Some(current.digest().as_str())
    {
        return Err(format!(
            "not the next version after version {} of {}",
            now.version, now.org
        ));
    }
    let succession = succession(current, next)?;
    crate::org_units::check_shape_change(now, body)?;
    body.validate()?;
    Ok(succession)
}

/// Whether `next` is the next version of `now` signed by the root key. A node that asked the root's
/// node for a change (a join, a device) takes only this from its answer; a recovery comes by gossip,
/// where the node counts its wait.
pub fn verify_root_successor(current: &SignedOrg, next: &SignedOrg) -> Result<(), String> {
    match verify_successor(current, next)? {
        Succession::Root => Ok(()),
        _ => Err("not signed by the current root key".into()),
    }
}

/// The node of the new root that `next` hands the org's other nodes to: the one the start in `current` named, and only
/// when `next` is a finish that `verify_successor` takes. A version, or a sender, that is anything else moves no one:
/// where a node sends what it sends to the root is decided by what the recovery key signed.
pub fn root_node_after(current: &SignedOrg, next: &SignedOrg) -> Option<String> {
    match verify_successor(current, next) {
        Ok(Succession::RecoveryFinish) => current.body.root.pending.as_ref()?.node.clone(),
        _ => None,
    }
}

fn succession(current: &SignedOrg, next: &SignedOrg) -> Result<Succession, String> {
    // A version that names a unit is a unit's key's, and only its rule takes it; every other version is checked
    // with `verify`, which refuses a document that names a unit or carries a mark.
    if next.unit.is_some() {
        return crate::unit_keys::succession(current, next);
    }
    let (now, body) = (&current.body.root, &next.body.root);
    let is_signed_by = |key: &PublicKey| next.signer == now.account && next.verify(Kind::Org, key);
    if is_signed_by(&now.public_key) {
        if body.pending.is_some() {
            return Err("the root key does not start a recovery".into());
        }
        if now.recovery.is_some() && body.recovery != now.recovery {
            return Err("only the recovery key replaces the recovery key".into());
        }
        return Ok(Succession::Root);
    }
    if !now.recovery.as_ref().is_some_and(is_signed_by) {
        return Err("not signed by the current root key".into());
    }
    let mut expected = OrgDefinition::successor_of(current, next.body.at.clone());
    let succession = match &now.pending {
        None => {
            let pending = body
                .pending
                .as_ref()
                .ok_or("a recovery start names no change")?;
            if pending.public_key.is_none()
                && pending.recovery.is_none()
                && pending.sequencer.is_none()
            {
                return Err("a recovery start names no change".into());
            }
            expected.root.pending = Some(pending.clone());
            Succession::RecoveryStart
        }
        Some(pending) => {
            // A finished recovery sets the sequencer key its start named, and none when it named none, and clears
            // every delegation: the root that handed them out, and the node that held the old sequencer key, are
            // the ones being replaced.
            expected.root = Root {
                account: now.account.clone(),
                public_key: pending.public_key.clone().unwrap_or(now.public_key.clone()),
                recovery: pending.recovery.clone().or(now.recovery.clone()),
                pending: None,
                sequencer: pending.sequencer.clone(),
                delegations: vec![],
                agent_delegations: vec![],
            };
            Succession::RecoveryFinish
        }
    };
    if expected != next.body {
        return Err("the recovery key changes nothing but the root".into());
    }
    Ok(succession)
}
