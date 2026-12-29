//! What a suspension of a unit's key reaches, on the root's node: the key it was made for, wherever that key is named
//! again, and the delegations handed on from it, and never a new key of the same unit.
mod common;

use agency_core::unit_delegations::{
    remove_delegation, set_agent_delegation, set_delegation, suspend, suspended_by,
};
use agency_core::unit_take_back::{plan, take_back};
use agency_proto::agent_unit_keys::AgentDelegation;
use agency_proto::org::{OrgDefinition, SignedOrg};
use agency_proto::org_units::Agent;
use agency_proto::unit_keys::Delegation;
use agency_proto::{AccountKey, Signed};
use common::agent_unit::{acme, current, nested_org};
use common::{body, id, post, Running};
use reqwest::StatusCode;

const FILE: &str = "suspended-unit-keys.json";

fn key(seed: u8) -> AccountKey {
    AccountKey::from_seed([seed; 32])
}

/// Delegates `dev`, its whole subtree, to scout's key of `seed`.
fn hand_dev(alice: &Running, seed: u8) {
    let dev =
        AgentDelegation::new(id("dev"), id("scout"), key(seed).public()).with_whole_subtree(vec![]);
    set_agent_delegation(&alice.node, &acme(), dev).unwrap();
}

/// Delegates `qa`, handed on from `dev`, to tester's key of `seed`.
fn hand_qa(alice: &Running, seed: u8) {
    let qa = AgentDelegation::new(id("qa"), id("tester"), key(seed).public())
        .with_under(Some(id("dev")))
        .with_whole_subtree(vec![]);
    set_agent_delegation(&alice.node, &acme(), qa).unwrap();
}

/// What the root's node answers to a version of `unit`'s key of `seed` that adds the agent `name` to the unit.
async fn status_of(alice: &Running, unit: &str, seed: u8, name: &str) -> StatusCode {
    let holder = if unit == "dev" { "scout" } else { "tester" };
    let next = OrgDefinition::successor_of(&current(alice), alice.node.now_text());
    let added = Agent::new(id(name), name, Some(id(unit))).with_added_by(Some(id(holder)));
    let agents = next.agents().iter().cloned().chain([added]).collect();
    let next = next.with_agents(agents);
    let doc = Signed::sign_agent_unit(next, id(unit), id(holder), None, &key(seed)).unwrap();
    answer_to(alice, &doc).await
}

async fn answer_to(alice: &Running, doc: &SignedOrg) -> StatusCode {
    let path = "/fed/v1/orgs/acme/unit-versions";
    let sent = post(alice, path, &serde_json::to_value(doc).unwrap()).send();
    body(sent.await.unwrap()).await.0
}

fn set_suspended(alice: &Running, unit: &str, is_suspended: bool) {
    suspend(&alice.node, &acme(), &id(unit), is_suspended).unwrap();
}

#[tokio::test]
async fn a_new_key_of_a_unit_is_marked_after_the_one_before_it_was_suspended() {
    let alice = nested_org().await;
    hand_dev(&alice, 1);
    set_suspended(&alice, "dev", true);
    assert_eq!(
        status_of(&alice, "dev", 1, "w1").await,
        StatusCode::FORBIDDEN
    );

    // Set anew over the delegation, and set after it was taken away.
    hand_dev(&alice, 2);
    assert_eq!(status_of(&alice, "dev", 2, "w1").await, StatusCode::OK);
    set_suspended(&alice, "dev", true);
    remove_delegation(&alice.node, &acme(), &id("dev")).unwrap();
    hand_dev(&alice, 3);
    assert_eq!(status_of(&alice, "dev", 3, "w2").await, StatusCode::OK);
}

#[tokio::test]
async fn a_suspended_key_that_is_named_again_stays_suspended() {
    let alice = nested_org().await;
    hand_dev(&alice, 1);
    set_suspended(&alice, "dev", true);
    remove_delegation(&alice.node, &acme(), &id("dev")).unwrap();
    hand_dev(&alice, 1);
    assert_eq!(
        status_of(&alice, "dev", 1, "w1").await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        suspended_by(&alice.node, &current(&alice).body, &id("dev")).unwrap(),
        Some(id("dev"))
    );
    set_suspended(&alice, "dev", false);
    assert_eq!(status_of(&alice, "dev", 1, "w1").await, StatusCode::OK);
}

#[tokio::test]
async fn a_resume_lets_only_the_key_the_unit_has_now() {
    let alice = nested_org().await;
    hand_dev(&alice, 1);
    set_suspended(&alice, "dev", true);
    hand_dev(&alice, 2);
    set_suspended(&alice, "dev", true);
    set_suspended(&alice, "dev", false);
    assert_eq!(status_of(&alice, "dev", 2, "w1").await, StatusCode::OK);
    hand_dev(&alice, 1);
    assert_eq!(
        status_of(&alice, "dev", 1, "w2").await,
        StatusCode::FORBIDDEN
    );

    // Without a delegation the owner's word is about the unit: nothing of it stays suspended.
    remove_delegation(&alice.node, &acme(), &id("dev")).unwrap();
    set_suspended(&alice, "dev", false);
    hand_dev(&alice, 1);
    assert_eq!(status_of(&alice, "dev", 1, "w2").await, StatusCode::OK);
}

#[tokio::test]
async fn a_suspension_stops_the_delegations_handed_on_from_the_key_and_not_the_one_above_it() {
    let alice = nested_org().await;
    hand_dev(&alice, 1);
    hand_qa(&alice, 2);
    set_suspended(&alice, "dev", true);
    assert_eq!(
        status_of(&alice, "qa", 2, "w1").await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        suspended_by(&alice.node, &current(&alice).body, &id("qa")).unwrap(),
        Some(id("dev")),
        "the unit whose key is suspended is named"
    );
    set_suspended(&alice, "dev", false);
    assert_eq!(status_of(&alice, "qa", 2, "w1").await, StatusCode::OK);

    set_suspended(&alice, "qa", true);
    assert_eq!(
        status_of(&alice, "qa", 2, "w2").await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(status_of(&alice, "dev", 1, "w2").await, StatusCode::OK);
}

#[tokio::test]
async fn a_take_back_suspends_the_key_below_that_it_brings_back() {
    let alice = nested_org().await;
    hand_dev(&alice, 1);
    hand_qa(&alice, 2);
    let before = current(&alice).body.version;
    remove_delegation(&alice.node, &acme(), &id("qa")).unwrap();

    let plan = plan(&alice.node, &acme(), &id("dev"), Some(before)).unwrap();
    assert_eq!(plan.suspends, [id("dev"), id("qa")], "the owner reads both");
    take_back(&alice.node, &acme(), &id("dev"), plan).unwrap();

    set_suspended(&alice, "dev", false);
    assert_eq!(
        status_of(&alice, "qa", 2, "w1").await,
        StatusCode::FORBIDDEN
    );
    set_suspended(&alice, "qa", false);
    assert_eq!(status_of(&alice, "qa", 2, "w1").await, StatusCode::OK);
}

#[tokio::test]
async fn a_take_back_suspends_the_key_below_that_it_replaces_too() {
    let alice = nested_org().await;
    hand_dev(&alice, 1);
    hand_qa(&alice, 2);
    let before = current(&alice).body.version;
    hand_qa(&alice, 3);
    let plan = plan(&alice.node, &acme(), &id("dev"), Some(before)).unwrap();
    take_back(&alice.node, &acme(), &id("dev"), plan).unwrap();
    set_suspended(&alice, "dev", false);
    assert_eq!(
        status_of(&alice, "qa", 2, "w1").await,
        StatusCode::FORBIDDEN
    );
    hand_qa(&alice, 3);
    assert_eq!(
        status_of(&alice, "qa", 3, "w1").await,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn a_unit_an_earlier_release_suspended_stays_so_for_any_key_until_it_is_resumed() {
    let alice = nested_org().await;
    std::fs::write(alice.data_dir().join(FILE), r#"{"acme":["dev"]}"#).unwrap();
    for seed in [1, 2] {
        hand_dev(&alice, seed);
        assert_eq!(
            status_of(&alice, "dev", seed, "w1").await,
            StatusCode::FORBIDDEN
        );
    }
    set_suspended(&alice, "dev", false);
    assert_eq!(status_of(&alice, "dev", 2, "w1").await, StatusCode::OK);
}

#[tokio::test]
async fn a_persons_key_is_suspended_by_the_key_too() {
    let alice = nested_org().await;
    let hand = |seed: u8| {
        let person = Delegation {
            unit: id("dev"),
            account: id("bob"),
            public_key: key(seed).public(),
            units: 4,
            agents: 4,
        };
        set_delegation(&alice.node, &acme(), person).unwrap();
        suspended_by(&alice.node, &current(&alice).body, &id("dev")).unwrap()
    };
    assert_eq!(hand(1), None);
    set_suspended(&alice, "dev", true);
    assert_eq!(hand(2), None, "a new key is not suspended");
    assert_eq!(hand(1), Some(id("dev")));
}
