//! The proof the org's definition says a node's teams ask it for (agency#5153, `nodes[].proof`), set and cleared on the
//! root key's node. The node itself reads nothing here: a team's runtime takes the keys from the definition it verified.
use crate::error::{Error, ErrorKind, Result};
use crate::orgs::amend;
use crate::units::require_units;
use crate::Node;
use agency_proto::client::home_node_origin;
use agency_proto::org::SignedOrg;
use agency_proto::org_nodes::{NodeProof, OrgNode};
use agency_proto::Id;

/// Asks the teams of the node at `url` for `proof` (`None` asks for none), in one version signed by the root key. A node
/// the definition does not describe yet is added under `label`; one it describes keeps its name unless `label` is given.
pub fn set(
    node: &Node,
    org: &Id,
    url: &str,
    label: Option<String>,
    proof: Option<NodeProof>,
) -> Result<SignedOrg> {
    let origin = home_node_origin(url)
        .ok_or_else(|| Error::bad_request(format!("{url} is not a node's origin")))?;
    amend(node, org, |body| {
        require_units(body)?;
        let nodes = with_proof(body.nodes(), &origin, label, proof)?;
        *body = body.clone().with_nodes(nodes);
        Ok(())
    })
}

/// `nodes` with the entry of `origin` asked for `proof`, refused when that changes nothing.
fn with_proof(
    nodes: &[OrgNode],
    origin: &str,
    label: Option<String>,
    proof: Option<NodeProof>,
) -> Result<Vec<OrgNode>> {
    let mut all = nodes.to_vec();
    let Some(at) = all.iter().position(|one| one.origin == origin) else {
        if proof.is_none() {
            return Err(Error::not_found(format!(
                "the org does not describe the node {origin}"
            )));
        }
        let label = label.ok_or_else(|| {
            Error::bad_request(format!(
                "the org does not describe the node {origin} yet: give it a name with --label"
            ))
        })?;
        all.push(OrgNode::new(origin, label).with_proof(proof));
        return Ok(all);
    };
    let old = all[at].clone();
    let label = label.unwrap_or_else(|| old.label.clone());
    if old.proof == proof && old.label == label {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!("the node {origin} is already set this way"),
        ));
    }
    all[at] = old.with_label(label).with_proof(proof);
    Ok(all)
}
