//! What the owner reads before the root key signs a version an agent's unit key signed, which the node holds for them:
//! each change in it is named, a key it sets for an agent ahead of an agent it adds.
mod common;

use agency_core::pending_root;
use agency_core::unit_delegations::set_agent_delegation;
use agency_proto::agent_unit_keys::AgentDelegation;
use agency_proto::org::{OrgDefinition, SignedOrg};
use agency_proto::org_units::Agent;
use agency_proto::{AccountKey, Signed};
use common::agent_unit::{acme, agent_key, current, nested_org};
use common::{body, id, post, Running};
use reqwest::StatusCode;

/// alice's org, with the whole of `dev` delegated to scout's key.
async fn alice_with_a_holder() -> Running {
    let alice = nested_org().await;
    let dev = AgentDelegation::new(id("dev"), id("scout"), agent_key().public())
        .with_whole_subtree(vec![]);
    set_agent_delegation(&alice.node, &acme(), dev).unwrap();
    alice
}

fn tester_key() -> AccountKey {
    AccountKey::from_seed([0x72; 32])
}

/// The next version of alice's org, signed by scout's key: `qa` goes to a key of tester's, and with `adds_worker` an
/// agent is added too.
fn handed_on(alice: &Running, adds_worker: bool) -> SignedOrg {
    let mut next = OrgDefinition::successor_of(&current(alice), alice.node.now_text());
    let qa = AgentDelegation::new(id("qa"), id("tester"), tester_key().public())
        .with_under(Some(id("dev")))
        .with_reach(vec![], vec![id("tester")], vec![]);
    next.root.agent_delegations.push(qa);
    if adds_worker {
        let worker =
            Agent::new(id("worker"), "Worker", Some(id("dev"))).with_added_by(Some(id("scout")));
        let agents = next.agents().iter().cloned().chain([worker]).collect();
        next = next.with_agents(agents);
    }
    Signed::sign_agent_unit(next, id("dev"), id("scout"), None, &agent_key()).unwrap()
}

/// What the presence prompt says of the one version that waits, once `doc` is sent.
async fn prompt_of(alice: &Running, doc: &SignedOrg) -> String {
    let path = "/fed/v1/orgs/acme/unit-versions";
    let sent = post(alice, path, &serde_json::to_value(doc).unwrap()).send();
    let (status, answer) = body(sent.await.unwrap()).await;
    assert_eq!(status, StatusCode::ACCEPTED, "held for the owner: {answer}");
    let held = pending_root::waiting(&alice.node).unwrap();
    assert_eq!(held.len(), 1);
    held[0].named(&current(alice).body)
}

fn key_of_qa() -> String {
    let code = tester_key().public().pairing_code();
    format!("set a key of unit qa for agent tester (pairing code {code}, under unit dev")
}

#[tokio::test]
async fn each_change_of_a_held_version_is_named_before_the_root_key_signs_it() {
    let alice = alice_with_a_holder().await;
    let doc = handed_on(&alice, true);
    let prompt = prompt_of(&alice, &doc).await;
    let at = |words: &str| {
        prompt
            .find(words)
            .unwrap_or_else(|| panic!("{words} is not named: {prompt}"))
    };
    assert!(at(&key_of_qa()) < at("add agent worker"), "{prompt}");

    // What the root key signs on these words: the version with the new key in it.
    let ids: Vec<String> = pending_root::waiting(&alice.node)
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect();
    let run = pending_root::sign_held(&alice.node, &acme(), &ids)
        .await
        .unwrap();
    assert_eq!(run.signed.len(), 1, "{:?}", run.dropped);
    let delegations = current(&alice).body.root.agent_delegations;
    assert!(
        delegations.iter().any(|one| one.unit == id("qa")),
        "signed with the key of qa in it"
    );
}

#[tokio::test]
async fn a_key_is_named_in_a_held_version_that_changes_nothing_else() {
    let alice = alice_with_a_holder().await;
    let doc = handed_on(&alice, false);
    let prompt = prompt_of(&alice, &doc).await;
    assert!(prompt.contains(&key_of_qa()), "{prompt}");
}
