//! Sending a signed version out: to the nodes of the org's teams through the outbox, and telling the teams a version
//! removed, and what this node forgets when the root changes hands.
use crate::error::Result;
use crate::node::Node;
use crate::outbox::{enqueue, Parcel, ParcelBody};
use crate::push_devices::keep_org;
use agency_proto::org::{SignedOrg, TeamPlace};
use agency_proto::OrgDefinition;

/// Saves a new version and queues it for every other node that hosts one of the org's teams. Teams that
/// run here are skipped even if their place names another origin.
pub(crate) fn publish(node: &Node, doc: &SignedOrg) -> Result<()> {
    keep_org(node, doc)?;
    let me = node.url();
    let targets = doc
        .body
        .teams()
        .filter(|team| !node.runs_here(&doc.body.org, &team.id))
        .map(|team| team.node)
        .filter(|url| url != &me)
        .collect();
    queue_for(node, doc, targets)
}

/// Queues `doc` for each of the nodes, once each.
pub(super) fn queue_for(node: &Node, doc: &SignedOrg, mut targets: Vec<String>) -> Result<()> {
    targets.sort();
    targets.dedup();
    let now = node.now_text();
    for to in targets {
        enqueue(
            node,
            &Parcel::new(to, ParcelBody::Org(Box::new(doc.clone())), &now),
        )?;
    }
    Ok(())
}

/// The teams `previous` lists and `next` does not.
pub(super) fn removed_teams(previous: &OrgDefinition, next: &OrgDefinition) -> Vec<TeamPlace> {
    let is_listed = |team: &TeamPlace| next.team(&team.id).is_some();
    previous.teams().filter(|team| !is_listed(team)).collect()
}

/// Queues the version that removes a team for that team's own node as well. Versions go to the nodes of
/// the teams still listed, so without this the node of a removed team would not hear it was removed.
pub(super) fn tell_removed(node: &Node, previous: &OrgDefinition, doc: &SignedOrg) -> Result<()> {
    let me = node.url();
    let kept: Vec<String> = doc.body.teams().map(|team| team.node).collect();
    let targets = removed_teams(previous, &doc.body)
        .into_iter()
        .map(|team| team.node)
        .filter(|url| url != &me && !kept.contains(url))
        .collect();
    queue_for(node, doc, targets)
}

/// A root key this node made for a recovery that was then cancelled will sign nothing: it is forgotten.
pub(super) fn forget_cancelled_root(node: &Node, previous: &SignedOrg, next: &SignedOrg) {
    let made = previous
        .body
        .root
        .pending
        .as_ref()
        .and_then(|one| one.public_key.as_ref());
    let Some(made) = made else { return };
    let is_cancelled = next.body.root.pending.is_none() && &next.body.root.public_key != made;
    if is_cancelled && node.root_keys().holds(&next.body.org, made) {
        let _ = node.root_keys().forget(&next.body.org, made);
    }
}

/// After a version that names a new root (signed by the old one, as `verify_successor` checked), the
/// trust this node keeps for the org moves to the new root, so a later first copy is checked against it.
pub(super) fn follow_new_root(node: &Node, previous: &SignedOrg, next: &SignedOrg) -> Result<()> {
    let (old, new) = (&previous.body.root.public_key, &next.body.root.public_key);
    if old == new {
        return Ok(());
    }
    let (org, from, to) = (&next.body.org, old.fingerprint(), new.fingerprint());
    node.update_config(|config| config.retrust(org, &from, to))
}

/// A team the org removed has no view to keep: this node's replica of it is deleted.
pub(super) fn forget_removed(
    node: &Node,
    previous: &OrgDefinition,
    next: &OrgDefinition,
) -> Result<()> {
    for team in removed_teams(previous, next) {
        node.store().delete_replica(&next.org, &team.id)?;
    }
    Ok(())
}
