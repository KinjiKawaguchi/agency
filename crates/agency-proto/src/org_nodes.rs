//! The org's nodes as its definition describes them (agency#4633, capability `orgNodes`): each node's name, the kind of
//! runtime it runs teams with, its funding threshold, and who may read its funding. They were each node's own
//! configuration and drifted between nodes; signed in the definition, every node reads the same. Only the root key
//! writes them: a node is a machine of the whole org, and its threshold decides which login new sessions run on.
//!
//! What stays on the node is what is the machine's own: keys, tokens, logins, ports, paths and the command that starts
//! a runtime. A definition is read by every member, so nothing here is a secret.
use crate::ids::Id;
use crate::org::{label_ok_to_write, OrgDefinition};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use ts_rs::TS;

pub(crate) mod proof;

pub use proof::{NodeProof, NodeProofMode, MAX_PROOF_KEYS};

/// The most nodes a definition describes.
pub const MAX_NODES: usize = 50;
/// The most members that may read one node's funding.
pub const MAX_FUNDING_READERS: usize = 100;
/// The most bytes of a runtime's name.
pub const MAX_RUNTIME_BYTES: usize = 40;

/// One node of the org.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct OrgNode {
    /// The node's origin, written one way (`client::home_node_origin`): the place `units[].team.node` names it by.
    pub origin: String,
    /// What the org calls the node.
    pub label: String,
    /// The kind of runtime the node runs its teams with, for example `scrum-harness`: a lowercase ASCII letter first,
    /// then lowercase letters, digits and `-`. The node chooses its own command for it. Left out while the org says
    /// nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<String>,
    /// The node's funding rules. Left out while the org says nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub funding: Option<NodeFundingRules>,
    /// The proof a team's runtime asks the node for (capability `orgNodeProof`). Left out when it asks for none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proof: Option<NodeProof>,
}

impl OrgNode {
    pub fn new(origin: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            origin: origin.into(),
            label: label.into(),
            runtime: None,
            funding: None,
            proof: None,
        }
    }

    /// The same node, called `label`.
    pub fn with_label(self, label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ..self
        }
    }

    /// The same node, running its teams with `runtime` (`None` takes it away).
    pub fn with_runtime(self, runtime: Option<String>) -> Self {
        Self { runtime, ..self }
    }

    /// The same node, with these funding rules (`None` takes them away).
    pub fn with_funding(self, funding: Option<NodeFundingRules>) -> Self {
        Self { funding, ..self }
    }

    /// The same node, asked for this proof (`None` asks for none).
    pub fn with_proof(self, proof: Option<NodeProof>) -> Self {
        Self { proof, ..self }
    }
}

/// A node's funding rules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct NodeFundingRules {
    /// The percent of a source's 7-day window past which new sessions go to another source, 1 to 100: one value for
    /// every source of the node. Left out for the node's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seven_day_threshold: Option<u8>,
    /// The members who may read the node's funding, each pinned to the fingerprint of the account key it reads with.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<NodeFundingReader>>")]
    pub readers: Vec<NodeFundingReader>,
}

impl NodeFundingRules {
    pub fn new() -> Self {
        Self {
            seven_day_threshold: None,
            readers: vec![],
        }
    }

    pub fn with_seven_day_threshold(self, seven_day_threshold: Option<u8>) -> Self {
        Self {
            seven_day_threshold,
            ..self
        }
    }

    pub fn with_readers(self, readers: Vec<NodeFundingReader>) -> Self {
        Self { readers, ..self }
    }
}

impl Default for NodeFundingRules {
    fn default() -> Self {
        Self::new()
    }
}

/// A member who may read a node's funding, with the key it reads with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct NodeFundingReader {
    pub member: Id,
    /// The fingerprint of the member's account key (`PublicKey::fingerprint`, 32 lowercase hex digits). A member whose
    /// key changes reads nothing until a version names the new one.
    pub key: String,
}

impl NodeFundingReader {
    pub fn new(member: Id, key: impl Into<String>) -> Self {
        Self {
            member,
            key: key.into(),
        }
    }
}

impl OrgDefinition {
    /// The node of `origin` as the definition describes it, when it does.
    pub fn node(&self, origin: &str) -> Option<&OrgNode> {
        self.nodes.iter().find(|node| node.origin == origin)
    }
}

/// The nodes of a definition: at most `MAX_NODES`, each origin once and written one way, and each field in its form.
pub(crate) fn validate(definition: &OrgDefinition) -> Result<(), String> {
    if definition.nodes.len() > MAX_NODES {
        return Err(format!("an org describes at most {MAX_NODES} nodes"));
    }
    let mut origins = HashSet::new();
    for node in &definition.nodes {
        if !origins.insert(&node.origin) {
            return Err(format!("node {} appears twice", node.origin));
        }
        check_node(node)?;
    }
    proof::check_apart(definition)
}

/// One node's fields, each in its form.
pub fn check_node(node: &OrgNode) -> Result<(), String> {
    let origin = &node.origin;
    if crate::client::home_node_origin(origin).as_deref() != Some(origin.as_str()) {
        return Err(format!(
            "node {origin}: an origin is https://<host>[:<port>], or http:// on the loopback, written in lowercase with no default port and no '/'"
        ));
    }
    let named = |why: &str| format!("node {origin}: {why}");
    if !label_ok_to_write(&node.label) {
        return Err(named(
            "a label is 1 to 80 characters, with no control or hidden character",
        ));
    }
    if let Some(runtime) = &node.runtime {
        check_runtime(runtime).map_err(|why| named(&why))?;
    }
    if let Some(funding) = &node.funding {
        check_funding(funding).map_err(|why| named(&why))?;
    }
    if let Some(proof) = &node.proof {
        proof::check_form(proof).map_err(|why| named(&why))?;
    }
    Ok(())
}

/// Whether `runtime` names a kind of runtime in its form.
pub fn check_runtime(runtime: &str) -> Result<(), String> {
    let is_name_char = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-';
    let in_form = (1..=MAX_RUNTIME_BYTES).contains(&runtime.len())
        && runtime.bytes().all(is_name_char)
        && runtime.as_bytes()[0].is_ascii_lowercase();
    if in_form {
        Ok(())
    } else {
        Err(format!(
            "a runtime is 1 to {MAX_RUNTIME_BYTES} lowercase letters, digits and '-', a letter first"
        ))
    }
}

/// Funding rules that say something, with a threshold of 1 to 100 and each reader once, pinned to a fingerprint.
fn check_funding(funding: &NodeFundingRules) -> Result<(), String> {
    if funding.seven_day_threshold.is_none() && funding.readers.is_empty() {
        return Err("funding rules say nothing: leave them out".into());
    }
    if funding
        .seven_day_threshold
        .is_some_and(|threshold| !(1..=100).contains(&threshold))
    {
        return Err("a 7-day threshold is a percent from 1 to 100".into());
    }
    if funding.readers.len() > MAX_FUNDING_READERS {
        return Err(format!(
            "at most {MAX_FUNDING_READERS} members read a node's funding"
        ));
    }
    let mut members = HashSet::new();
    for reader in &funding.readers {
        if !members.insert(&reader.member) {
            return Err(format!("member {} reads the funding twice", reader.member));
        }
        if !is_fingerprint(&reader.key) {
            return Err(format!(
                "the key of reader {} is not a fingerprint (32 lowercase hex digits)",
                reader.member
            ));
        }
    }
    Ok(())
}

fn is_fingerprint(raw: &str) -> bool {
    raw.len() == 32
        && raw
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(test)]
mod tests;
