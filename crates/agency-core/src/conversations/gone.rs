//! Whether the agent or the team of a conversation has left the org, so that sending a message again would change nothing
//! (docs/protocol.md, "Refusals": `agentGone`, `teamGone`). It is said only where the versions of the org this node keeps
//! show it: one had the agent or the team, and the current one does not. Where the node cannot tell, it says nothing.
//! An agent of a team this node runs is judged by the same rule that refuses a message to it (`mapping_here`).
use crate::agent_keys::{mapping_here, Mapping};
use crate::error::{Error, Result};
use crate::node::Node;
use agency_proto::org::{SignedOrg, TeamPlace};
use agency_proto::refusal::RefusalCode;
use agency_proto::{Id, OrgDefinition};

/// The most versions read to find out whether an agent or a team was there: an open conversation is read again and again.
pub const MOST_VERSIONS_READ: usize = 100;

/// The definition of `org` this node holds. An org it holds none of is not found, in the words `missing`, and gone; one
/// it cannot read is this node's failure and never "gone".
pub(super) fn definition(node: &Node, org: &Id, missing: &str) -> Result<SignedOrg> {
    node.store()
        .load_org(org)?
        .ok_or_else(|| Error::not_found(missing).with_code(RefusalCode::TeamGone))
}

/// The place of `team` in `current`, or not found in the words `missing`: gone when an earlier version had the team.
pub(super) fn place(
    node: &Node,
    current: &OrgDefinition,
    team: &Id,
    missing: &str,
) -> Result<TeamPlace> {
    current.team(team).ok_or_else(|| {
        let error = Error::not_found(missing);
        if earlier(node, current).any(|doc| doc.body.team(team).is_some()) {
            error.with_code(RefusalCode::TeamGone)
        } else {
            error
        }
    })
}

/// Whether the agent that `team` knew as `name` has left the org. `is_offered` is what the team says of the name now, or
/// none when the team could not be asked: a name that no map ties to an agent, and that the team still offers or may
/// offer, still takes messages.
pub(super) fn is_agent_gone(
    node: &Node,
    current: &OrgDefinition,
    team: &Id,
    name: &str,
    is_offered: Option<bool>,
) -> bool {
    match mapping_here(node, &current.org, team, name) {
        Ok(Mapping::Removed(id)) => earlier(node, current).any(|doc| has_agent(&doc.body, &id)),
        Ok(Mapping::Unmapped) => {
            is_offered == Some(false) && has_left_with_its_name(node, current, team, name)
        }
        Ok(Mapping::Present(_)) | Err(_) => false,
    }
}

/// Whether the newest version that named `name` for `team` tied it to an agent the current one does not have. The
/// current version is asked first: a name it still ties to someone is theirs, whoever it was before.
fn has_left_with_its_name(node: &Node, current: &OrgDefinition, team: &Id, name: &str) -> bool {
    if current.team_parties(team).is_none() || named(current, team, name).is_some() {
        return false;
    }
    let was = earlier(node, current).find_map(|doc| {
        let id = named(&doc.body, team, name)?.clone();
        Some((has_agent(&doc.body, &id), id))
    });
    was.is_some_and(|(was_agent, id)| {
        was_agent && !has_agent(current, &id) && !current.people.iter().any(|one| one.id == id)
    })
}

/// The id that `definition` ties `name` of `team` to.
fn named<'a>(definition: &'a OrgDefinition, team: &Id, name: &str) -> Option<&'a Id> {
    definition
        .team_parties(team)?
        .participants
        .iter()
        .find(|(known, _)| known.as_str() == name)
        .map(|(_, id)| id)
}

fn has_agent(definition: &OrgDefinition, id: &Id) -> bool {
    definition.agents().iter().any(|agent| &agent.id == id)
}

/// The newest `MOST_VERSIONS_READ` versions before `current`, newest first, up to the first this node does not keep or
/// cannot read: past it, the node does not know which version was the newest to name something.
fn earlier<'a>(node: &'a Node, current: &'a OrgDefinition) -> impl Iterator<Item = SignedOrg> + 'a {
    (1..current.version)
        .rev()
        .take(MOST_VERSIONS_READ)
        .map_while(move |version| {
            node.store()
                .load_org_version(&current.org, version)
                .ok()
                .flatten()
        })
}
