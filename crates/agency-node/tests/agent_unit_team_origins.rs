//! On the root's node (agency#3525): a version of an agent's unit key that moves a team to a node no team of the org
//! runs on is held for the owner (202) and marks nothing, and the team stays where it was until the owner signs the
//! held body; a move between the org's nodes is marked at once (200). The decision itself is `agency-proto`'s
//! (`tests/agent_unit_team_origins.rs`); this is the route that answers it.
mod common;

use agency_core::{pending_root, unit_delegations};
use agency_proto::clock::Duration;
use agency_proto::org::{OrgDefinition, SignedOrg};
use agency_proto::{AccountKey, Signed};
use common::agent_unit::{acme, agent_key, current};
use common::{body, id, post, put_org_in_units, Running};
use reqwest::StatusCode;

const ONE: &str = "https://one.example";
const TWO: &str = "https://two.example";
/// A node that runs no team of the org (read, so that the capability check before signing passes for it).
const OUTSIDE: &str = "https://outside.example";

/// Keeps `origin` as read, of this release, so that signing a version that names it waits on nothing.
fn read_as_this_release(alice: &Running, origin: &str) {
    let now = alice.node.now_text();
    let read = agency_core::peer_about::PeerAbout {
        about: Some(agency_proto::about::About::of_release("0.0.0")),
        read_at: Some(now.clone()),
        tried_at: now,
        ..Default::default()
    };
    let mut abouts = alice.node.store().peer_abouts(&acme()).unwrap();
    abouts.insert(origin.to_owned(), read);
    alice
        .node
        .store()
        .save_peer_abouts(&acme(), &abouts)
        .unwrap();
}

/// alice's org in units: `dev` delegated to `scout`'s key with its whole unit in reach, and below it the teams `qa` on
/// `ONE` and `web` on `TWO`.
async fn two_teams_below() -> Running {
    let (alice, _) = common::alice().await;
    put_org_in_units(
        &alice,
        serde_json::json!([
            { "id": "top", "label": "Acme", "head": "alice" },
            { "id": "dev", "label": "Dev", "parent": "top", "head": "alice" },
            { "id": "qa", "label": "QA", "parent": "dev", "team": { "node": ONE } },
            { "id": "web", "label": "Web", "parent": "dev", "team": { "node": TWO } },
        ]),
        serde_json::json!([{ "id": "scout", "label": "Scout", "unit": "dev" }]),
        &[("alice", "top")],
        "top",
    );
    for origin in [ONE, TWO, OUTSIDE] {
        read_as_this_release(&alice, origin);
    }
    unit_delegations::set_sequencer_key(&alice.node, &acme()).unwrap();
    let until = agency_proto::clock::format(alice.node.now() + Duration::days(30));
    let (units, agents) = unit_delegations::whole_unit(&current(&alice).body, &id("dev"));
    let delegation = agency_proto::agent_unit_keys::AgentDelegation::new(
        id("dev"),
        id("scout"),
        agent_key().public(),
    )
    .with_until(Some(until))
    .with_reach(units, agents, vec![])
    .with_limits(5, 50, 50, 5);
    unit_delegations::set_agent_delegation(&alice.node, &acme(), delegation).unwrap();
    alice
}

fn signed_by(
    alice: &Running,
    key: &AccountKey,
    edit: impl FnOnce(&mut OrgDefinition),
) -> SignedOrg {
    let mut body = OrgDefinition::successor_of(&current(alice), alice.node.now_text());
    edit(&mut body);
    Signed::sign_agent_unit(body, id("dev"), id("scout"), None, key).unwrap()
}

fn moved_to(node: &'static str) -> impl FnOnce(&mut OrgDefinition) {
    move |body| {
        for unit in body.units_mut().iter_mut().filter(|one| one.id == id("qa")) {
            unit.team.as_mut().unwrap().node = node.into();
        }
    }
}

fn node_of_qa(alice: &Running) -> String {
    current(alice)
        .body
        .teams()
        .find(|team| team.id == id("qa"))
        .unwrap()
        .node
}

async fn send(alice: &Running, doc: &SignedOrg) -> (StatusCode, serde_json::Value) {
    let path = "/fed/v1/orgs/acme/unit-versions";
    body(
        post(alice, path, &serde_json::to_value(doc).unwrap())
            .send()
            .await
            .unwrap(),
    )
    .await
}

// T1
#[tokio::test]
async fn a_move_to_the_node_of_another_team_is_marked_at_once() {
    let alice = two_teams_below().await;
    let before = current(&alice).body.version;
    let (status, answer) = send(&alice, &signed_by(&alice, &agent_key(), moved_to(TWO))).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(current(&alice).body.version, before + 1);
    assert_eq!(node_of_qa(&alice), TWO);
}

// T2
#[tokio::test]
async fn a_move_to_a_node_outside_the_org_is_held_until_the_owner_signs_it() {
    let alice = two_teams_below().await;
    let before = current(&alice).body.version;
    let (status, answer) = send(&alice, &signed_by(&alice, &agent_key(), moved_to(OUTSIDE))).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{answer}");
    assert_eq!(current(&alice).body.version, before, "nothing is taken");
    assert_eq!(alice.sequencer_keys.signed(), 0, "nothing is marked");
    assert_eq!(node_of_qa(&alice), ONE, "qa stays where it was");
    let held = pending_root::waiting(&alice.node).unwrap();
    assert_eq!(held.len(), 1);
    let desk = held[0].as_ref_for_desk();
    assert!(
        desk.changes.iter().any(|line| line.contains(OUTSIDE)),
        "the owner is told where: {:?}",
        desk.changes
    );
    let ids: Vec<String> = held.into_iter().map(|one| one.id).collect();
    let run = pending_root::sign_held(&alice.node, &acme(), &ids)
        .await
        .unwrap();
    assert_eq!(run.signed.len(), 1, "{:?}", run.dropped);
    assert_eq!(current(&alice).body.version, before + 1);
    assert_eq!(node_of_qa(&alice), OUTSIDE, "moved once the owner signed");
}
