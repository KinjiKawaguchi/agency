//! The root sets and clears the proof a node's teams ask it for (agency#5153): each is one version signed by the root
//! key, and a change that would change nothing, or that the definition does not take, signs none.
mod common;

use agency_core::members::remove_member;
use agency_core::{node_proofs, units, Error, ErrorKind};
use agency_proto::org::SignedOrg;
use agency_proto::org_nodes::{NodeProof, NodeProofMode};
use agency_proto::{AccountKey, Id, PublicKey};
use common::{alice, id, joined_bob, Running};

const MAC: &str = "https://mac.example";

fn acme() -> Id {
    id("acme")
}

fn current(alice: &Running) -> SignedOrg {
    alice.node.store().load_org(&acme()).unwrap().unwrap()
}

fn key(seed: u8) -> PublicKey {
    AccountKey::from_seed([seed; 32]).public()
}

fn refused(result: Result<SignedOrg, Error>, kind: ErrorKind) -> String {
    let error = result.expect_err("refused");
    assert_eq!(error.kind, kind, "{}", error.message);
    error.message
}

#[tokio::test]
async fn the_root_sets_a_proof_replaces_its_key_and_clears_it() {
    let (alice, _) = alice().await;
    units::org_shape(&alice.node, &acme()).unwrap();
    let set = |label: Option<&str>, proof: Option<NodeProof>| {
        node_proofs::set(&alice.node, &acme(), MAC, label.map(str::to_owned), proof)
    };
    let warn = NodeProof::new(NodeProofMode::Warn, vec![key(0xa7)]);
    let before = current(&alice).body.version;

    let said = refused(set(Some("Mac"), None), ErrorKind::NotFound);
    assert!(said.contains("does not describe"), "{said}");
    let said = refused(set(None, Some(warn.clone())), ErrorKind::BadRequest);
    assert!(said.contains("--label"), "{said}");
    assert_eq!(current(&alice).body.version, before, "nothing was signed");

    let named = set(Some("Mac"), Some(warn.clone())).unwrap();
    assert_eq!(named.body.version, before + 1);
    assert_eq!(named.body.node(MAC).unwrap().proof, Some(warn.clone()));
    refused(set(None, Some(warn)), ErrorKind::Conflict);

    let both = NodeProof::new(NodeProofMode::Require, vec![key(0xa7), key(0xa8)]);
    let replaced = set(None, Some(both.clone())).unwrap();
    let entry = replaced.body.node(MAC).unwrap();
    assert_eq!((entry.label.as_str(), &entry.proof), ("Mac", &Some(both)));

    let cleared = set(None, None).unwrap();
    assert_eq!(cleared.body.node(MAC).unwrap().proof, None);
}

#[tokio::test]
async fn the_root_key_is_never_named_as_a_nodes_proof_key() {
    let (alice, _) = alice().await;
    units::org_shape(&alice.node, &acme()).unwrap();
    let before = current(&alice).body;
    let proof = NodeProof::new(NodeProofMode::Require, vec![before.root.public_key.clone()]);
    let said = refused(
        node_proofs::set(&alice.node, &acme(), MAC, Some("Mac".into()), Some(proof)),
        ErrorKind::BadRequest,
    );
    assert!(said.contains("proof key"), "{said}");
    assert_eq!(current(&alice).body.version, before.version);
}

#[tokio::test]
async fn a_member_whose_key_a_proof_names_is_not_removed_until_it_names_another() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    units::org_shape(&alice.node, &acme()).unwrap();
    let account = bob.node.key().public();
    let proof = |key: PublicKey| NodeProof::new(NodeProofMode::Require, vec![key]);
    node_proofs::set(
        &alice.node,
        &acme(),
        MAC,
        Some("Mac".into()),
        Some(proof(account)),
    )
    .unwrap();
    let before = current(&alice).body.version;

    let said = refused(
        remove_member(&alice.node, &acme(), &id("bob")),
        ErrorKind::Conflict,
    );
    assert!(
        said.contains(&format!("the proof of node {MAC} names its account key")),
        "{said}"
    );
    assert_eq!(current(&alice).body.version, before, "nothing was signed");

    node_proofs::set(&alice.node, &acme(), MAC, None, Some(proof(key(0xa7)))).unwrap();
    remove_member(&alice.node, &acme(), &id("bob")).unwrap();
}
