//! The node's proof as the definition names it (agency#5153, capability `orgNodeProof`): the key a team's runtime takes a
//! node's calls by (see `nodeProof` in docs/protocol.md), and whether it asks for that proof. It is a member of
//! `nodes[]`, so only the root key writes it.
//!
//! A node proves its calls with its own account key, so a key named here may be an account key. It is never a key that
//! stands for something else in the definition: the root's, the recovery or sequencer key (or one a started recovery
//! names), a key of a delegation, a device's key or a revoked one. The definition does not say which member runs a node,
//! so which account's key it is is the root's to choose.
use crate::client::home_node_origin;
use crate::ids::Id;
use crate::keys::PublicKey;
use crate::org::OrgDefinition;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The most keys a node's proof names: the node's key, and the next one while it is replaced.
pub const MAX_PROOF_KEYS: usize = 2;

/// What a runtime does with a call that carries no proof that holds. A node with no `proof` is asked for none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum NodeProofMode {
    Warn,
    Require,
}

impl NodeProofMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Warn => "warn",
            Self::Require => "require",
        }
    }
}

/// The proof a runtime asks a node for: a proof signed by any of `keys` holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct NodeProof {
    pub mode: NodeProofMode,
    pub keys: Vec<PublicKey>,
}

impl NodeProof {
    pub fn new(mode: NodeProofMode, keys: Vec<PublicKey>) -> Self {
        Self { mode, keys }
    }
}

/// Why keys may not be the keys of a node's proof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeysFault {
    Count,
    Twice,
    Reserved,
}

/// What is wrong with `keys` as the keys of a node's proof, where `reserved` are the keys that stand for something else:
/// there is at least one and at most `MAX_PROOF_KEYS`, none twice, and none of `reserved`.
pub(crate) fn keys_fault<K: PartialEq>(keys: &[K], reserved: &[K]) -> Option<KeysFault> {
    if keys.is_empty() || keys.len() > MAX_PROOF_KEYS {
        return Some(KeysFault::Count);
    }
    let mut positions = keys.iter().enumerate();
    if positions.any(|(at, key)| keys[..at].contains(key)) {
        return Some(KeysFault::Twice);
    }
    keys.iter()
        .any(|key| reserved.contains(key))
        .then_some(KeysFault::Reserved)
}

/// The keys of `definition` that no node proves with.
fn reserved_keys(definition: &OrgDefinition) -> Vec<PublicKey> {
    let root = &definition.root;
    let pending = root.pending.iter().flat_map(|one| {
        [&one.public_key, &one.recovery, &one.sequencer]
            .into_iter()
            .flatten()
    });
    let delegated = root
        .delegations
        .iter()
        .map(|one| &one.public_key)
        .chain(root.agent_delegations.iter().map(|one| &one.public_key));
    let devices = definition
        .people
        .iter()
        .flat_map(|person| person.devices.iter().map(|device| &device.public_key));
    std::iter::once(&root.public_key)
        .chain(root.recovery.iter())
        .chain(root.sequencer.iter())
        .chain(pending)
        .chain(delegated)
        .chain(devices)
        .chain(definition.revoked.iter())
        .cloned()
        .collect()
}

impl OrgDefinition {
    /// The proof the runtime of team `team` asks its node for: that of the entry of `nodes[]` for the node the team runs
    /// on, the two origins compared as `home_node_origin` writes them. None for a unit that is no team.
    pub fn team_proof(&self, team: &Id) -> Option<&NodeProof> {
        let origin = home_node_origin(&self.team(team)?.node)?;
        self.node(&origin)?.proof.as_ref()
    }

    /// A proof key of this definition that was a member's account key in `before` and is no member's any more, with the
    /// origin of the node that names it: the member left, and their key would go on being taken as the node's.
    pub fn departed_proof_key(&self, before: &OrgDefinition) -> Option<(&str, &PublicKey)> {
        let is_account = |definition: &OrgDefinition, key: &PublicKey| {
            definition
                .people
                .iter()
                .any(|person| person.public_key.as_ref() == Some(key))
        };
        self.nodes()
            .iter()
            .filter_map(|node| node.proof.as_ref().map(|proof| (node, proof)))
            .flat_map(|(node, proof)| proof.keys.iter().map(move |key| (node, key)))
            .find(|(_, key)| is_account(before, key) && !is_account(self, key))
            .map(|(node, key)| (node.origin.as_str(), key))
    }
}

/// The form of one node's proof, on its own: one or two Ed25519 keys (what an account key is), none twice.
pub(super) fn check_form(proof: &NodeProof) -> Result<(), String> {
    match keys_fault(&proof.keys, &[]) {
        Some(KeysFault::Count) => {
            return Err(format!("a proof names 1 to {MAX_PROOF_KEYS} keys"));
        }
        Some(KeysFault::Twice) => return Err("a proof names a key twice".into()),
        Some(KeysFault::Reserved) | None => {}
    }
    if !proof.keys.iter().all(PublicKey::is_ed25519) {
        return Err("a node's proof key must be Ed25519".into());
    }
    Ok(())
}

/// Whether every node's proof keys stand for nothing else in the definition.
pub(super) fn check_apart(definition: &OrgDefinition) -> Result<(), String> {
    let proofs = definition
        .nodes()
        .iter()
        .filter_map(|node| node.proof.as_ref().map(|proof| (&node.origin, proof)));
    let reserved = reserved_keys(definition);
    for (origin, proof) in proofs {
        if keys_fault(&proof.keys, &reserved) == Some(KeysFault::Reserved) {
            return Err(format!(
                "node {origin}: a proof key is the root's, a recovery or sequencer key, a delegation's, a device's or a revoked key"
            ));
        }
    }
    Ok(())
}
