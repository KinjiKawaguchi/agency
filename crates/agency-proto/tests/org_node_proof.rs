//! The node's proof as the definition names it (agency#5153). The properties:
//! - what a runtime takes as a node's proof changes only with a version the root key signed: a version signed by a
//!   person's unit key or by an agent's key that adds, changes or removes a `proof` is refused, and a signed version
//!   whose proof was altered after signing does not verify;
//! - a key that stands for something else in the definition (the root's, a recovery or sequencer key, a delegation's,
//!   a device's, a revoked one) is never a proof key, and an account key may be one;
//! - a proof names one or two Ed25519 keys, none twice.
//!
//! Assumed: the delegation fixtures of `agent_unit_key_vectors` and `unit_key_vectors`, and that a runtime reads
//! `proof` only from a definition it has verified against the org's root key.
mod common;

use agency_proto::about::Capability;
use agency_proto::agent_unit_keys::{check_agent_change, Arming};
use agency_proto::keys::{AccountKey, PublicKey};
use agency_proto::org::{verify_successor, Device, OrgDefinition, SignedOrg, Succession};
use agency_proto::org_nodes::{NodeProof, NodeProofMode, OrgNode};
use agency_proto::signed::{Kind, Signed};
use common::agent_unit_key_vectors::{agent_delegated, scout_delegation};
use common::unit_key_vectors::{delegated, recovery, sequencer, unit_key, unit_signed};
use common::*;

const MAC: &str = "https://mac.example";

fn root() -> AccountKey {
    AccountKey::from_seed([1; 32])
}

/// A key that stands for nothing else in the fixtures.
fn node_key(seed: u8) -> PublicKey {
    AccountKey::from_seed([0xa0 + seed; 32]).public()
}

fn warn(keys: Vec<PublicKey>) -> NodeProof {
    NodeProof::new(NodeProofMode::Warn, keys)
}

fn mac(proof: Option<NodeProof>) -> Vec<OrgNode> {
    vec![OrgNode::new(MAC, "Mac").with_proof(proof)]
}

/// A version signed by the root after `before`, whose Mac has `proof`.
fn described(before: &SignedOrg, proof: Option<NodeProof>) -> SignedOrg {
    let body = OrgDefinition::successor_of(before, AT.into()).with_nodes(mac(proof));
    let signed = Signed::sign(Kind::Org, body, id("alice"), &root()).unwrap();
    assert_eq!(verify_successor(before, &signed), Ok(Succession::Root));
    signed
}

/// Every change of a node's proof from `warn` with the first key: taken away, another mode, another key, one more key.
fn other_proofs() -> Vec<Option<NodeProof>> {
    vec![
        None,
        Some(NodeProof::new(NodeProofMode::Require, vec![node_key(1)])),
        Some(warn(vec![node_key(2)])),
        Some(warn(vec![node_key(1), node_key(2)])),
    ]
}

#[test]
fn a_persons_unit_key_never_changes_what_is_taken_as_a_nodes_proof() {
    let base = described(
        &delegated(&root(), &genesis(&root())),
        Some(warn(vec![node_key(1)])),
    );
    for proof in other_proofs() {
        let next = unit_signed(&base, |body| {
            *body = body.clone().with_nodes(mac(proof.clone()));
        });
        assert!(next.body.validate().is_ok(), "{proof:?}");
        let why = verify_successor(&base, &next).unwrap_err();
        assert!(
            why.contains("changes only what is below that unit"),
            "{proof:?}: {why}"
        );
    }
}

#[test]
fn an_agents_key_never_changes_what_is_taken_as_a_nodes_proof() {
    let base = described(
        &agent_delegated(&root(), &genesis(&root())),
        Some(warn(vec![node_key(1)])),
    );
    for proof in other_proofs() {
        let after = OrgDefinition::successor_of(&base, AT.into()).with_nodes(mac(proof.clone()));
        assert!(after.validate().is_ok(), "{proof:?}");
        let why = check_agent_change(&base.body, &after, &scout_delegation()).unwrap_err();
        assert!(
            why.contains("changes only what is in its reach"),
            "{proof:?}: {why}"
        );
    }
}

#[test]
fn a_proof_altered_after_the_root_signed_does_not_verify() {
    let before = genesis(&root());
    let units = delegated(&root(), &before);
    let signed = described(&units, Some(warn(vec![node_key(1)])));
    let mut altered = signed.clone();
    altered.body = altered.body.with_nodes(mac(Some(warn(vec![node_key(2)]))));
    assert!(verify_successor(&units, &altered).is_err());
}

/// The delegated fixture with a device for alice and a revoked key, so that every role a key may have is held by one.
fn every_role() -> OrgDefinition {
    let before = delegated(&root(), &genesis(&root()));
    let mut body = OrgDefinition::successor_of(&before, AT.into());
    let person = body
        .people
        .iter_mut()
        .find(|person| person.account == id("alice"))
        .unwrap();
    let device = AccountKey::from_seed([0x51; 32]).public();
    person.devices = vec![Device::new(
        device.device_id(),
        "Phone".into(),
        device,
        agency_proto::Timestamp::parse(AT).unwrap(),
    )];
    body.revoked = vec![AccountKey::from_seed([0x52; 32]).public()];
    assert!(body.validate().is_ok(), "{:?}", body.validate());
    body
}

#[test]
fn a_key_that_stands_for_something_else_is_never_a_proof_key() {
    let body = every_role();
    let taken = [
        ("the root key", root().public()),
        ("the recovery key", recovery().public()),
        ("the sequencer key", sequencer().public()),
        ("a delegation's key", unit_key().public()),
        ("a device's key", AccountKey::from_seed([0x51; 32]).public()),
        ("a revoked key", AccountKey::from_seed([0x52; 32]).public()),
    ];
    for (role, key) in taken {
        // Alone, and as the second key of a replacement.
        for keys in [vec![key.clone()], vec![node_key(1), key.clone()]] {
            let why = body.clone().with_nodes(mac(Some(warn(keys)))).validate();
            // The root key of the fixture is alice's account key, which the rule names as the root's.
            let why = why.expect_err(role);
            assert!(why.contains("a proof key is"), "{role}: {why}");
        }
    }
}

#[test]
fn an_account_key_may_be_a_proof_key() {
    let body = every_role();
    let account = body
        .people
        .iter()
        .filter_map(|person| person.public_key.clone())
        .find(|key| key != &body.root.public_key)
        .expect("a member whose account key is not the root's");
    let named = body.with_nodes(mac(Some(warn(vec![account]))));
    assert!(named.validate().is_ok(), "{:?}", named.validate());
}

#[test]
fn a_proof_names_one_or_two_ed25519_keys_and_none_twice() {
    let body = every_role();
    let validated =
        |keys: Vec<PublicKey>| body.clone().with_nodes(mac(Some(warn(keys)))).validate();
    assert!(validated(vec![node_key(1)]).is_ok());
    assert!(validated(vec![node_key(1), node_key(2)]).is_ok());
    for (keys, cause) in [
        (vec![], "a proof names 1 to 2 keys"),
        (
            vec![node_key(1), node_key(2), node_key(3)],
            "a proof names 1 to 2 keys",
        ),
        (vec![node_key(1), node_key(1)], "a proof names a key twice"),
    ] {
        let why = validated(keys).unwrap_err();
        assert!(why.contains(cause), "{why}");
    }
}

#[test]
fn a_version_uses_the_capability_exactly_when_a_node_has_a_proof() {
    let body = every_role();
    for (proof, uses) in [(None, false), (Some(warn(vec![node_key(1)])), true)] {
        let named = body.clone().with_nodes(mac(proof));
        assert_eq!(
            Capability::used_by(&named).contains(&Capability::OrgNodeProof),
            uses
        );
    }
}

/// The agent-held fixture with the node of team `night`, which the Mac runs, asked for `proof`, and nothing else.
fn night_on_the_mac(proof: NodeProof) -> SignedOrg {
    let base = agent_delegated(&root(), &genesis(&root()));
    let mut body = OrgDefinition::successor_of(&base, AT.into());
    let night = body
        .units_mut()
        .iter_mut()
        .find(|one| one.id == id("night"))
        .unwrap();
    *night = night.clone().with_team(MAC);
    let body = body.with_nodes(mac(Some(proof)));
    let signed = Signed::sign(Kind::Org, body, id("alice"), &root()).unwrap();
    assert_eq!(verify_successor(&base, &signed), Ok(Succession::Root));
    signed
}

#[test]
fn an_agents_key_that_takes_a_proved_team_away_waits_for_the_owner() {
    let base = night_on_the_mac(warn(vec![node_key(1)]));
    let mut after = OrgDefinition::successor_of(&base, AT.into());
    let night = after
        .units_mut()
        .iter_mut()
        .find(|one| one.id == id("night"))
        .unwrap();
    night.team = None;
    let verdict = check_agent_change(&base.body, &after, &scout_delegation()).unwrap();
    assert_eq!(verdict.arming, vec![Arming::TeamProof(id("night"))]);
}

#[test]
fn an_agents_key_does_not_remove_the_member_whose_key_a_proof_names() {
    // erin is in `ops`, the agent's unit; the key is her account key in the fixture.
    let erin = AccountKey::from_seed([0x47; 32]).public();
    let base = night_on_the_mac(warn(vec![erin]));
    let mut after = OrgDefinition::successor_of(&base, AT.into());
    after.people.retain(|person| person.id != id("erin"));
    let why = check_agent_change(&base.body, &after, &scout_delegation()).unwrap_err();
    assert!(why.contains("whose key the proof of node"), "{why}");
}
