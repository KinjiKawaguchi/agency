//! The org's newest version, for the agent that holds a unit's key (agency#2024; docs/protocol.md, "An agent-held
//! delegation"): the agent signs the next version from it, and sends it to the root's node.
use crate::error::{Error, Result};
use crate::node::Node;
use crate::orgs::load;
use agency_proto::agent_tools::check_name;
use agency_proto::org::SignedOrg;
use agency_proto::Id;

/// The newest version of `org` that this node holds, for `name`, an agent whose key this node granted (the call is admitted
/// by that grant, for the team and the agent it names) and that holds a delegation in it. It is the org's own signed document, which every member's node holds; the delegation is asked for so that an
/// agent with none is told no more than an agent that does not exist is.
pub fn org_version(node: &Node, org: &Id, name: &str) -> Result<SignedOrg> {
    check_name("the agent's name", name).map_err(Error::bad_request)?;
    let current = load(node, org)?;
    let holds_a_delegation = current
        .body
        .root
        .agent_delegations
        .iter()
        .any(|delegation| delegation.agent.as_str() == name);
    if !holds_a_delegation {
        return Err(Error::not_found(format!(
            "agent {name} holds no delegation in {org}"
        )));
    }
    Ok(current)
}
