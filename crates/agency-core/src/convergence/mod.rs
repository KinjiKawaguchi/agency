//! Which version of an org's definition this node holds, when it took it, and how far each of its teams' runtimes is
//! (docs/protocol.md, "Convergence"): what it says of itself to a member's signed read, and, in `overview`, what the
//! home node gives its owner of every node of the org.
mod behind;
mod overview;
mod peer_words;

pub use overview::{
    org_convergence, KeptConvergence, CAP_REACHED, KEPT_FOR, MAX_READS, NOT_KNOWN, NOT_SERVED,
    NO_ANSWER, REFUSED,
};
pub use peer_words::{PeerConvergence, MAX_TEAMS};

use crate::error::Result;
use crate::node::Node;
use crate::read_auth::{verify_read_once, ReadAuth};
use agency_proto::client::home_node_origin;
use agency_proto::clock;
use agency_proto::convergence::{NodeConvergence, TeamConvergence, TeamConvergenceState};
use agency_proto::org::{OrgDefinition, SignedOrg};
use agency_proto::{Id, Timestamp};

/// Notes, the first time this node keeps a version, when it took it, by its own clock.
pub(crate) fn note_taken(node: &Node, doc: &SignedOrg) -> Result<()> {
    let at = clock::format(node.now());
    node.store()
        .note_version_taken(&doc.body.org, doc.body.version, &at)
}

/// The answer to a member's signed read of `path` (`routes::convergence`): what this node holds of `org`, the same
/// for every member who asks.
pub async fn read_convergence(
    node: &Node,
    org: &Id,
    auth: &ReadAuth,
    path: &str,
) -> Result<NodeConvergence> {
    let doc = crate::unseen::stored_definition(node, org);
    verify_read_once(
        node,
        doc.as_ref().map(|doc| &doc.body),
        doc.is_some(),
        auth,
        "GET",
        path,
    )?;
    let Some(doc) = doc else {
        // `verify_read_once` refuses a read of an org this node does not hold, so this is not reached.
        return Err(crate::error::Error::not_found(format!(
            "this node does not hold org {org}"
        )));
    };
    own_convergence(node, &doc).await
}

/// What this node holds of the org of `doc`: its version, when it took it, and its teams.
pub async fn own_convergence(node: &Node, doc: &SignedOrg) -> Result<NodeConvergence> {
    let org = &doc.body.org;
    let took_at = node
        .store()
        .version_taken(org, doc.body.version)?
        .and_then(|at| Timestamp::parse(&at).ok());
    Ok(NodeConvergence {
        version: doc.body.version,
        took_at,
        teams: own_teams(node, &doc.body).await,
    })
}

/// Each team of the definition that this node serves, with whether its runtime answers, and each team the definition
/// places on this node that it is not set up to run. The teams are in the order of the definition.
async fn own_teams(node: &Node, definition: &OrgDefinition) -> Vec<TeamConvergence> {
    let org = &definition.org;
    let me = home_node_origin(&node.url());
    let me = &me;
    let states = definition.teams().map(|team| async move {
        let state = match node.hosted(org, &team.id) {
            Some(hosted) => Some(match node.runtime().described(&hosted).await {
                Ok(_) => TeamConvergenceState::Running { applied: None },
                Err(_) => TeamConvergenceState::NotStarted,
            }),
            None if me.is_some() && &home_node_origin(&team.node) == me => {
                Some(TeamConvergenceState::NotConfigured)
            }
            None => None,
        };
        state.map(|state| TeamConvergence {
            team: team.id.clone(),
            state,
        })
    });
    futures_util::future::join_all(states)
        .await
        .into_iter()
        .flatten()
        .collect()
}
