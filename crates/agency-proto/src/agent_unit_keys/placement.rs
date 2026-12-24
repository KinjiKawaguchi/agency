//! Where a version an agent's unit key signs puts a team (docs/protocol.md, "An agent-held delegation"). A team on a node
//! that runs no team of the version it follows is the owner's to place: the version is arming, so it waits for the root's
//! signature. A move between the nodes the org already has stays immediate.
use super::{Arming, Verdict};
use crate::client::home_node_origin;
use crate::org::OrgDefinition;

/// Whether a team on `node` is outside the org whose nodes' origins are `org`: the origin of `node`, compared as an envelope's
/// origin is, is not one of them. A node that has no origin is outside it.
pub(crate) fn is_outside_the_org(node: &str, org: &[String]) -> bool {
    home_node_origin(node).is_none_or(|origin| !org.contains(&origin))
}

/// Marks `verdict` arming for each team of `after` whose node's origin (`home_node_origin`, as an envelope's origin is) is not
/// the origin of a team of `before`. The nodes of the org are those of `before` alone: a node a team left, or one that only a
/// held version names, is outside it. An origin that cannot be normalized is never an org node. A team taken away arms
/// nothing, and neither does one left on the node it had: `before` is a valid definition (`validate` keeps each node an
/// origin), so that node's origin is one of `org`.
pub(super) fn check_team_nodes(
    before: &OrgDefinition,
    after: &OrgDefinition,
    verdict: &mut Verdict,
) {
    let org: Vec<String> = before
        .teams()
        .filter_map(|team| home_node_origin(&team.node))
        .collect();
    for team in after.teams() {
        if is_outside_the_org(&team.node, &org) {
            verdict
                .arming
                .push(Arming::TeamPlaced(team.id.clone(), team.node));
        }
    }
}

/// Marks `verdict` arming for each team of `before` that is asked for a node's proof and is not asked for the same one in
/// `after`: moved to a node with another or none, or taken away, so that it cannot be added again elsewhere by a later
/// version. What a team takes as its node's proof is the root's (docs/protocol.md, "The org's nodes"); where a team runs
/// is not, so the two are tied here.
pub(super) fn check_team_proofs(
    before: &OrgDefinition,
    after: &OrgDefinition,
    verdict: &mut Verdict,
) {
    for team in before.teams() {
        let asked = before.team_proof(&team.id);
        if asked.is_some() && after.team_proof(&team.id) != asked {
            verdict.arming.push(Arming::TeamProof(team.id));
        }
    }
}
