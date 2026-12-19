//! The key a node proves its calls that change a team's work with (agency#5114): its own account key, in the form the
//! harness pins as `runtime.nodeProof.key`. An org's root key is never used for it, so a node whose account key is the
//! root of an org it holds (an org made before root keys were kept apart) gives no key to pin.
use agency_core::Node;
use anyhow::{bail, Result};

/// The node's public key as the harness pins it, or why there is none to pin.
pub fn key_to_pin(node: &Node) -> Result<String> {
    let public = node.key().public();
    let roots_here: Vec<String> = node
        .store()
        .read_orgs()?
        .iter()
        .filter(|org| org.body.root.public_key == public)
        .map(|org| org.body.org.to_string())
        .collect();
    if !roots_here.is_empty() {
        bail!(
            "the root key of {} is this node's account key, which a proof must not be made with: move the root to a key of its own (agency root-rotate)",
            roots_here.join(", ")
        );
    }
    Ok(public.encoded())
}
