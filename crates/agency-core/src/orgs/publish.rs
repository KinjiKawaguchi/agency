//! Sending a signed version out: to the nodes of the org's teams through the outbox, and telling the teams a version
//! removed, and what this node forgets when the root changes hands.
use crate::error::Result;
use crate::node::Node;
use crate::outbox::{enqueue, Parcel, ParcelBody};
use crate::push_devices::keep_org;
use crate::team_moves::is_same_origin;
use agency_proto::org::{SignedOrg, TeamPlace};
use agency_proto::OrgDefinition;

/// Saves a new version and queues it for every other node that hosts one of the org's teams, and for the node of each
/// team the version before it placed elsewhere or no longer lists (the team moved to another node, or was removed): that
/// node would otherwise never hear that it lost the team, and would go on taking its decisions, messages and notices
/// on a definition that is out of date. Teams that run here are skipped even if their place names another origin.
pub(crate) fn publish(node: &Node, doc: &SignedOrg) -> Result<()> {
    keep_org(node, doc)?;
    let me = node.url();
    let mut targets: Vec<String> = doc
        .body
        .teams()
        .filter(|team| !node.runs_here(&doc.body.org, &team.id))
        .map(|team| team.node)
        .filter(|url| url != &me)
        .collect();
    let previous = match doc.body.version.checked_sub(1) {
        Some(version) => node.store().load_org_version(&doc.body.org, version)?,
        None => None,
    };
    if let Some(previous) = previous {
        targets.extend(former_nodes(&previous.body, &doc.body, &me));
    }
    queue_for(node, doc, targets)
}

/// The nodes that lost a team between `previous` and `next`, other than `me`: the node of each team of `previous` that
/// `next` places on another node (an origin written another way is the same node) or lists no more.
fn former_nodes(previous: &OrgDefinition, next: &OrgDefinition, me: &str) -> Vec<String> {
    previous
        .teams()
        .filter(|team| {
            next.team(&team.id)
                .is_none_or(|now| !is_same_origin(&now.node, &team.node))
        })
        .map(|team| team.node)
        .filter(|url| !is_same_origin(url, me))
        .collect()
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
/// trust this node keeps for the org moves to the new root, so a later first copy is checked against it. A recovery's
/// finish also moves where this node sends what it sends to the root: to the node the start named, and only to that one.
pub(super) fn follow_new_root(node: &Node, previous: &SignedOrg, next: &SignedOrg) -> Result<()> {
    let (old, new) = (&previous.body.root.public_key, &next.body.root.public_key);
    if old == new {
        return Ok(());
    }
    let (org, from, to) = (&next.body.org, old.fingerprint(), new.fingerprint());
    let root_node = agency_proto::org::root_node_after(previous, next);
    node.update_config(|config| config.retrust_at(org, &from, to, root_node.as_deref()))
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
