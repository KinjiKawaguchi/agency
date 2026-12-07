//! Where a team's node may be: at an address on the public internet. A version that places a team at an origin that
//! spells a local place (`agency_proto::public_address::names_a_local_place`) is refused when this node writes or takes
//! it, so that a team's place can not point every node of an org at the machine or the network of one of them.
use crate::error::{Error, Result};
use crate::node::Node;
use agency_proto::org::TeamPlace;
use agency_proto::public_address::names_a_local_place;
use agency_proto::OrgDefinition;

/// The teams of `next` whose origin is one `previous` did not give them (a new team, or a team moved), and that spell a
/// local place.
fn new_local_places(previous: Option<&OrgDefinition>, next: &OrgDefinition) -> Vec<TeamPlace> {
    next.teams()
        .filter(|team| names_a_local_place(&team.node))
        .filter(|team| {
            previous
                .and_then(|before| before.team(&team.id))
                .is_none_or(|before| before.node != team.node)
        })
        .collect()
}

/// Refuses `next` when it gives a team an origin that spells a local place and `previous` did not: always when an
/// agent's unit key signed it (`by_agent`), and otherwise unless this node's `federation.allowLocalOrigins` is on. A
/// team left where it was is no business of this check, so an org that already has such an origin can still be changed.
pub(crate) fn refuse_new_local_origins(
    node: &Node,
    previous: Option<&OrgDefinition>,
    next: &OrgDefinition,
    by_agent: bool,
) -> Result<()> {
    if !by_agent && node.config().federation.allow_local_origins {
        return Ok(());
    }
    match new_local_places(previous, next).first() {
        None => Ok(()),
        Some(team) => Err(Error::bad_request(format!(
            "team {} is placed at {}, which is not an address on the public internet",
            team.id, team.node
        ))),
    }
}

#[cfg(test)]
mod tests;
