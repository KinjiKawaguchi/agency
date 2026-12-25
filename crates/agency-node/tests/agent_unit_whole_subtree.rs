//! A delegation of the whole subtree and the lists a removal shortens (agency#4597), on the root's node: the root's own
//! removal takes what it removes out of every list, a holder's version that does the same is marked, and neither the
//! delegation nor such a version is written while a node of the org does not list `agentUnitWholeSubtree`. Two real
//! nodes: alice, the root, and bob, whose node runs the team `qa` below `dev`.
mod common;

use agency_core::peer_about::{read_origin, PeerAbout};
use agency_core::{reorganize, unit_delegations, unit_take_back, ErrorKind};
use agency_proto::about::About;
use agency_proto::agent_unit_keys::{delegation_of, without_removed, AgentDelegation};
use agency_proto::clock::{self, Duration};
use agency_proto::org::{OrgDefinition, SignedOrg};
use agency_proto::Signed;
use common::agent_unit::{acme, agent_key, current};
use common::{body, id, joined_bob, post, put_org_in_units, Running};
use reqwest::StatusCode;
use std::collections::BTreeMap;

/// alice's org in units: `dev` (the agents `scout` and `extra`) and `qa` below it, a team on bob's node, with the
/// sequencer key and no delegation yet.
async fn org_with_a_team_on_bob() -> (Running, Running) {
    let (alice, _) = common::alice().await;
    let bob = joined_bob(&alice).await;
    put_org_in_units(
        &alice,
        serde_json::json!([
            { "id": "top", "label": "Acme", "head": "alice" },
            { "id": "dev", "label": "Dev", "parent": "top", "head": "alice" },
            { "id": "qa", "label": "QA", "parent": "dev", "team": { "node": bob.url() } },
        ]),
        serde_json::json!([
            { "id": "scout", "label": "Scout", "unit": "dev" },
            { "id": "extra", "label": "Extra", "unit": "dev" },
        ]),
        &[("alice", "top")],
        "top",
    );
    read_origin(&alice.node, &acme(), &bob.url()).await.unwrap();
    unit_delegations::set_sequencer_key(&alice.node, &acme()).unwrap();
    (alice, bob)
}

fn delegation(alice: &Running) -> AgentDelegation {
    let until = clock::format(alice.node.now() + Duration::days(30));
    AgentDelegation::new(id("dev"), id("scout"), agent_key().public()).with_until(Some(until))
}

/// What alice keeps of bob: his release, without the capabilities `missing`.
fn bob_lists_all_but(alice: &Running, bob: &Running, missing: &[&str]) {
    let mut about = About::of_release("0.3.0");
    about
        .capabilities
        .retain(|one| !missing.contains(&one.as_str()));
    let read_at = clock::format(alice.node.now());
    let entry = PeerAbout {
        about: Some(about),
        read_at: Some(read_at.clone()),
        tried_at: read_at,
        ..PeerAbout::default()
    };
    alice
        .node
        .store()
        .save_peer_abouts(&acme(), &BTreeMap::from([(bob.url(), entry)]))
        .unwrap();
}

fn reorganized(alice: &Running, change: serde_json::Value) -> agency_core::Result<SignedOrg> {
    reorganize::reorganize(
        &alice.node,
        &acme(),
        &serde_json::from_value(change).unwrap(),
    )
}

/// The next version, signed by `scout`'s key, without `extra` (retired, and out of every list).
fn holder_removes_extra(alice: &Running) -> SignedOrg {
    let before = current(alice);
    let body = OrgDefinition::successor_of(&before, alice.node.now_text());
    let kept = body
        .agents()
        .iter()
        .filter(|one| one.id != id("extra"))
        .cloned()
        .collect();
    let mut retired = body.retired_agents().to_vec();
    retired.push(id("extra"));
    let body = body.clone().with_agents(kept).with_retired_agents(retired);
    let body = without_removed(&before.body, body);
    Signed::sign_agent_unit(body, id("dev"), id("scout"), None, &agent_key()).unwrap()
}

async fn send(alice: &Running, doc: &SignedOrg) -> (StatusCode, serde_json::Value) {
    let path = "/fed/v1/orgs/acme/unit-versions";
    let sent = post(alice, path, &serde_json::to_value(doc).unwrap());
    body(sent.send().await.unwrap()).await
}

#[tokio::test]
async fn the_root_adds_and_removes_below_a_whole_delegation_and_it_stays_as_it_was() {
    let (alice, _bob) = org_with_a_team_on_bob().await;
    let whole = delegation(&alice).with_whole_subtree(vec![]);
    unit_delegations::set_agent_delegation(&alice.node, &acme(), whole.clone()).unwrap();
    reorganized(
        &alice,
        serde_json::json!({ "agents": [{ "id": "runner", "label": "Runner", "unit": "qa" }] }),
    )
    .unwrap();
    let removed = reorganized(
        &alice,
        serde_json::json!({ "remove": { "agents": ["runner", "extra"] } }),
    );
    let doc = removed.unwrap();
    assert_eq!(delegation_of(&doc.body, &id("dev")), Some(&whole));
}

#[tokio::test]
async fn the_roots_removal_of_a_listed_agent_takes_it_out_of_the_list() {
    let (alice, _bob) = org_with_a_team_on_bob().await;
    let listed =
        delegation(&alice).with_reach(vec![id("qa")], vec![id("scout"), id("extra")], vec![]);
    unit_delegations::set_agent_delegation(&alice.node, &acme(), listed).unwrap();
    let doc = reorganized(
        &alice,
        serde_json::json!({ "remove": { "agents": ["extra"] } }),
    )
    .unwrap();
    let kept = delegation_of(&doc.body, &id("dev")).unwrap();
    assert_eq!(
        (&kept.units, &kept.agents),
        (&vec![id("qa")], &vec![id("scout")])
    );
}

#[tokio::test]
async fn a_whole_delegation_waits_for_every_node_of_the_org_to_list_it() {
    let (alice, bob) = org_with_a_team_on_bob().await;
    bob_lists_all_but(&alice, &bob, &["agentUnitWholeSubtree"]);
    let whole = delegation(&alice).with_whole_subtree(vec![]);
    let refused = unit_delegations::set_agent_delegation(&alice.node, &acme(), whole).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict);
    assert!(
        refused.message.contains("agentUnitWholeSubtree"),
        "{}",
        refused.message
    );
}

#[tokio::test]
async fn a_holders_version_that_shortens_a_list_is_marked_only_when_every_node_lists_the_rule() {
    let (alice, bob) = org_with_a_team_on_bob().await;
    let listed = delegation(&alice).with_reach(vec![], vec![id("scout"), id("extra")], vec![]);
    unit_delegations::set_agent_delegation(&alice.node, &acme(), listed).unwrap();
    bob_lists_all_but(&alice, &bob, &["agentUnitWholeSubtree"]);
    let before = current(&alice).body.version;
    let (status, answer) = send(&alice, &holder_removes_extra(&alice)).await;
    assert_eq!(status, StatusCode::CONFLICT, "{answer}");
    assert!(
        answer.to_string().contains("agentUnitWholeSubtree"),
        "{answer}"
    );
    assert_eq!(current(&alice).body.version, before, "nothing was marked");
    bob_lists_all_but(&alice, &bob, &[]);
    let (status, answer) = send(&alice, &holder_removes_extra(&alice)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let kept = current(&alice);
    assert!(kept.sequence.is_some(), "marked");
    let listed_now = delegation_of(&kept.body, &id("dev")).unwrap();
    assert_eq!(listed_now.agents, vec![id("scout")]);
}

/// A holder's version that leaves every list as it was (a whole delegation lists nothing) is marked while a node of the
/// org does not list the rule: only a list it shortens waits for every node.
#[tokio::test]
async fn a_holders_version_that_shortens_no_list_is_marked_while_a_node_does_not_list_the_rule() {
    let (alice, bob) = org_with_a_team_on_bob().await;
    let whole = delegation(&alice).with_whole_subtree(vec![]);
    unit_delegations::set_agent_delegation(&alice.node, &acme(), whole).unwrap();
    bob_lists_all_but(&alice, &bob, &["agentUnitWholeSubtree"]);
    let (status, answer) = send(&alice, &holder_removes_extra(&alice)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert!(current(&alice).sequence.is_some(), "marked");
}

#[tokio::test]
async fn a_take_back_relists_what_the_holder_removed_and_says_the_list_changes() {
    let (alice, _bob) = org_with_a_team_on_bob().await;
    let listed = delegation(&alice).with_reach(vec![], vec![id("scout"), id("extra")], vec![]);
    unit_delegations::set_agent_delegation(&alice.node, &acme(), listed).unwrap();
    let before = current(&alice).body.version;
    let (status, answer) = send(&alice, &holder_removes_extra(&alice)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let plan = unit_take_back::plan(&alice.node, &acme(), &id("dev"), Some(before)).unwrap();
    assert_eq!(
        plan.lines,
        [
            "brings back the agent extra",
            "returns the agent delegation of the unit dev to what it was",
        ]
    );
    let taken = unit_take_back::take_back(&alice.node, &acme(), &id("dev"), plan).unwrap();
    let doc = taken.doc.expect("a version was signed");
    let kept = delegation_of(&doc.body, &id("dev")).unwrap();
    assert_eq!(kept.agents, vec![id("scout"), id("extra")]);
}

#[tokio::test]
async fn a_take_back_brings_back_nothing_the_root_narrowed_and_then_removed() {
    let (alice, _bob) = org_with_a_team_on_bob().await;
    let listed = delegation(&alice).with_reach(vec![], vec![id("scout"), id("extra")], vec![]);
    unit_delegations::set_agent_delegation(&alice.node, &acme(), listed.clone()).unwrap();
    let earlier = current(&alice).body.version;
    let narrowed = listed.with_reach(vec![], vec![id("scout")], vec![]);
    unit_delegations::set_agent_delegation(&alice.node, &acme(), narrowed).unwrap();
    reorganized(
        &alice,
        serde_json::json!({ "remove": { "agents": ["extra"] } }),
    )
    .unwrap();
    let plan = unit_take_back::plan(&alice.node, &acme(), &id("dev"), Some(earlier)).unwrap();
    assert!(plan.lines.is_empty(), "{:?}", plan.lines);
}
