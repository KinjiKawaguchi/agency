//! The owner's take-back of an agent's delegation (agency#2024), on the root's node: the reach returns to an earlier
//! version in one version the root key signs, the key is suspended in the same step, and nothing the delegation could not
//! change is touched.
mod common;

use agency_core::agent_unit_changes::apply_as_agent;
use agency_core::orgs::amend;
use agency_core::reorganize::Reorganization;
use agency_core::unit_take_back::{plan, take_back};
use agency_core::{node_proofs, ErrorKind};
use agency_proto::keys::{AccountKey, PublicKey};
use agency_proto::org::Person;
use agency_proto::org_nodes::{NodeProof, NodeProofMode};
use common::agent_unit::{acme, agent_key, current, delegated_on_two_nodes as delegated};
use common::{id, Running};
use serde_json::json;

fn hire(name: &str) -> Reorganization {
    serde_json::from_value(json!({ "agents": [{ "id": name, "label": name, "unit": "dev" }] }))
        .unwrap()
}

async fn hired(bob: &Running, name: &str) {
    let sent = apply_as_agent(
        &bob.node,
        &acme(),
        &id("dev"),
        &id("scout"),
        &agent_key(),
        None,
        &hire(name),
    )
    .await;
    assert!(sent.is_ok(), "{sent:?}");
}

fn agent_ids(running: &Running) -> Vec<String> {
    let mut ids: Vec<String> = current(running)
        .body
        .agents()
        .iter()
        .map(|one| one.id.to_string())
        .collect();
    ids.sort();
    ids
}

#[tokio::test]
async fn a_take_back_returns_the_reach_to_a_version_and_suspends_the_key_in_the_same_step() {
    let (alice, bob) = delegated(5, 0).await;
    let before = current(&alice).body.version;
    hired(&bob, "w1").await;
    hired(&bob, "w2").await;
    let plan = plan(&alice.node, &acme(), &id("dev"), Some(before)).unwrap();
    assert_eq!(plan.target, before);
    assert_eq!(
        plan.lines,
        ["removes the agent w1", "removes the agent w2"],
        "the difference, as words"
    );
    assert_eq!(plan.suspends, [id("dev")]);
    let taken = take_back(&alice.node, &acme(), &id("dev"), plan).unwrap();
    let doc = taken.doc.expect("a version was signed");
    assert_eq!(doc.body.version, before + 3);
    assert_eq!(doc.unit, None, "the root key signed it");
    assert_eq!(agent_ids(&alice), ["scout"]);
    assert_eq!(
        alice.node.store().suspended_unit_keys(&acme()).unwrap(),
        [id("dev")]
    );
}

#[tokio::test]
async fn a_take_back_that_removes_a_member_whose_key_a_proof_names_is_refused_until_it_names_another(
) {
    let (alice, _bob) = delegated(5, 0).await;
    let before = current(&alice).body.version;
    // A member added to the unit after `before`, and a proof that names their account key.
    let account = AccountKey::from_seed([0x61; 32]).public();
    amend(&alice.node, &acme(), |body| {
        let dana = Person::new(id("dana"), "Dana", id("dana"), account.clone());
        let dana = body.person_in(dana, Some(id("dev")));
        body.people.push(dana);
        Ok(())
    })
    .unwrap();
    let earlier_plan = plan(&alice.node, &acme(), &id("dev"), Some(before)).unwrap();
    let name = |key: PublicKey| {
        let proof = NodeProof::new(NodeProofMode::Require, vec![key]);
        let label = Some("Mac".into());
        node_proofs::set(
            &alice.node,
            &acme(),
            "https://mac.example",
            label,
            Some(proof),
        )
        .unwrap();
    };
    name(account.clone());
    let version = current(&alice).body.version;

    let why = "the proof of node https://mac.example names the account key of a member this version removes";
    let at_the_plan = plan(&alice.node, &acme(), &id("dev"), Some(before)).unwrap_err();
    let at_the_signing = take_back(&alice.node, &acme(), &id("dev"), earlier_plan).unwrap_err();
    for error in [at_the_plan, at_the_signing] {
        assert_eq!(error.kind, ErrorKind::Conflict, "{error:?}");
        assert!(error.to_string().contains(why), "{error}");
        assert!(
            error.to_string().contains("agency unit-key-suspend"),
            "{error}"
        );
    }
    assert_eq!(current(&alice).body.version, version, "nothing was signed");
    assert!(alice
        .node
        .store()
        .suspended_unit_keys(&acme())
        .unwrap()
        .is_empty());

    name(AccountKey::from_seed([0x62; 32]).public());
    let plan = plan(&alice.node, &acme(), &id("dev"), Some(before)).unwrap();
    take_back(&alice.node, &acme(), &id("dev"), plan).unwrap();
    assert!(current(&alice).body.member(&id("dana")).is_none());
}

#[tokio::test]
async fn with_no_version_named_it_is_the_version_before_the_keys_newest() {
    let (alice, bob) = delegated(5, 0).await;
    hired(&bob, "w1").await;
    let after_w1 = current(&alice).body.version;
    hired(&bob, "w2").await;
    let plan = plan(&alice.node, &acme(), &id("dev"), None).unwrap();
    assert_eq!(plan.target, after_w1);
    assert_eq!(plan.lines, ["removes the agent w2"]);
}

#[tokio::test]
async fn a_signed_key_that_signed_nothing_needs_a_version_named() {
    let (alice, _bob) = delegated(5, 0).await;
    let error = plan(&alice.node, &acme(), &id("dev"), None).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict);
    let newest = current(&alice).body.version;
    let error = plan(&alice.node, &acme(), &id("dev"), Some(newest)).unwrap_err();
    assert_eq!(error.kind, ErrorKind::BadRequest, "not before the newest");
    let error = plan(&alice.node, &acme(), &id("top"), Some(1)).unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::NotFound,
        "a unit with no agent's key"
    );
}

#[tokio::test]
async fn a_reach_that_is_as_it_was_signs_no_version_and_the_key_is_suspended_all_the_same() {
    let (alice, bob) = delegated(5, 0).await;
    hired(&bob, "w1").await;
    let version = current(&alice).body.version;
    let plan = plan(&alice.node, &acme(), &id("dev"), Some(version - 1)).unwrap();
    let again = take_back(&alice.node, &acme(), &id("dev"), plan).unwrap();
    assert!(again.doc.is_some());
    let newest = current(&alice).body.version;
    let plan = plan_of_nothing(&alice, version - 1);
    assert!(plan.lines.is_empty());
    let nothing = take_back(&alice.node, &acme(), &id("dev"), plan).unwrap();
    assert!(nothing.doc.is_none());
    assert_eq!(current(&alice).body.version, newest);
    assert_eq!(
        alice.node.store().suspended_unit_keys(&acme()).unwrap(),
        [id("dev")]
    );
}

fn plan_of_nothing(alice: &Running, version: u64) -> agency_core::unit_take_back::TakeBackPlan {
    plan(&alice.node, &acme(), &id("dev"), Some(version)).unwrap()
}

#[tokio::test]
async fn a_key_that_is_suspended_marks_nothing_after_the_take_back() {
    let (alice, bob) = delegated(5, 0).await;
    let before = current(&alice).body.version;
    hired(&bob, "w1").await;
    let p = plan(&alice.node, &acme(), &id("dev"), Some(before)).unwrap();
    take_back(&alice.node, &acme(), &id("dev"), p).unwrap();
    let sent = apply_as_agent(
        &bob.node,
        &acme(),
        &id("dev"),
        &id("scout"),
        &agent_key(),
        None,
        &hire("w3"),
    )
    .await;
    assert!(sent.is_err(), "{sent:?}");
    assert_eq!(agent_ids(&alice), ["scout"]);
}

#[tokio::test]
async fn only_the_roots_node_takes_back() {
    let (_alice, bob) = delegated(5, 0).await;
    let error = plan(&bob.node, &acme(), &id("dev"), Some(1)).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Forbidden);
}

#[tokio::test]
async fn a_take_back_does_nothing_while_the_suspended_keys_cannot_be_read() {
    let (alice, bob) = delegated(5, 0).await;
    let before = current(&alice).body.version;
    hired(&bob, "w1").await;
    let p = plan(&alice.node, &acme(), &id("dev"), Some(before)).unwrap();
    let path = alice.data_dir().join("suspended-unit-keys.json");
    std::fs::write(&path, "{ not a record").unwrap();
    let newest = current(&alice).body.version;

    let error = take_back(&alice.node, &acme(), &id("dev"), p).unwrap_err();

    assert!(error.message.contains("could not be read"), "{error:?}");
    assert_eq!(
        current(&alice).body.version,
        newest,
        "no version was signed"
    );
    assert_eq!(std::fs::read_to_string(path).unwrap(), "{ not a record");
}
