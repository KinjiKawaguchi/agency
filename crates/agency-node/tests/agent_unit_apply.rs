//! An agent's unit key (agency#2024), on the node the agent runs from: the change is signed with the key the agent holds
//! in a file, sent to the root's node, and kept as the root's node marks it; a version the root's node holds for its
//! owner is answered with its handle; a key that is not the delegation's signs nothing.
mod common;

use agency_core::agent_unit_changes::apply_as_agent;
use agency_core::reorganize::Reorganization;
use agency_core::unit_changes::Sent;
use agency_core::unit_delegations::suspend_delegations_of_key;
use agency_core::ErrorKind;
use agency_proto::clock::Duration;
use agency_proto::AccountKey;
use common::agent_unit::{
    acme, agent_key, current, delegated_on_two_nodes as delegated, delegated_with_rates,
};
use common::{id, Running};
use serde_json::json;

fn hire(name: &str) -> Reorganization {
    serde_json::from_value(json!({ "agents": [{ "id": name, "label": name, "unit": "dev" }] }))
        .unwrap()
}

async fn apply(
    bob: &Running,
    key: &AccountKey,
    change: &Reorganization,
) -> agency_core::Result<Sent> {
    let note = Some("staffing".to_owned());
    apply_as_agent(
        &bob.node,
        &acme(),
        &id("dev"),
        &id("scout"),
        key,
        note,
        change,
    )
    .await
}

#[tokio::test]
async fn the_agents_node_signs_with_the_key_it_holds_and_keeps_what_the_root_marks() {
    let (alice, bob) = delegated(5, 0).await;
    let Sent::Marked(marked) = apply(&bob, &agent_key(), &hire("worker")).await.unwrap() else {
        panic!("held");
    };
    assert_eq!(marked.unit, Some(id("dev")));
    assert_eq!(marked.note.as_deref(), Some("staffing"));
    assert!(marked.sequence.is_some(), "marked by the root's node");
    let worker = marked
        .body
        .agents()
        .iter()
        .find(|one| one.id == id("worker"))
        .unwrap();
    assert_eq!(
        worker.added_by(),
        Some(&id("scout")),
        "written as the agent's own"
    );
    assert_eq!(current(&bob), *marked, "kept on the agent's node");
    assert_eq!(current(&alice), *marked, "and on the root's");
}

fn fire(name: &str) -> Reorganization {
    serde_json::from_value(json!({ "remove": { "agents": [name] } })).unwrap()
}

#[tokio::test]
async fn a_version_with_more_removals_than_the_delegation_allows_is_held_and_answered_with_its_handle(
) {
    let (alice, bob) = delegated(5, 0).await;
    let Sent::Marked(hired) = apply(&bob, &agent_key(), &hire("w1")).await.unwrap() else {
        panic!("held");
    };
    let Sent::Held(held) = apply(&bob, &agent_key(), &fire("w1")).await.unwrap() else {
        panic!("marked");
    };
    assert!(!held.pending.is_empty());
    assert_eq!(current(&alice), *hired, "nothing more was signed");
    assert_eq!(current(&bob), *hired);
}

#[tokio::test]
async fn past_the_hourly_limit_the_root_asks_it_to_try_again_later() {
    let (alice, bob) = delegated(1, 0).await;
    let Sent::Marked(first) = apply(&bob, &agent_key(), &hire("w1")).await.unwrap() else {
        panic!("held");
    };
    let error = apply(&bob, &agent_key(), &hire("w2")).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::TooMany);
    assert_eq!(current(&alice), *first, "nothing more was signed");
}

/// Both nodes' clocks move on together.
fn advance(nodes: [&Running; 2], by: Duration) {
    for one in nodes {
        one.clock.advance(by);
    }
}

#[tokio::test]
async fn the_hourly_limit_counts_the_versions_of_the_last_hour_to_the_second() {
    let (alice, bob) = delegated_with_rates(Some(1), None).await;
    apply(&bob, &agent_key(), &hire("w1")).await.unwrap();
    advance([&alice, &bob], Duration::hours(1));
    let error = apply(&bob, &agent_key(), &hire("w2")).await.unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::TooMany,
        "a version an hour old still counts"
    );
    advance([&alice, &bob], Duration::seconds(1));
    let marked = apply(&bob, &agent_key(), &hire("w2")).await;
    assert!(matches!(marked, Ok(Sent::Marked(_))), "{marked:?}");
}

#[tokio::test]
async fn the_daily_limit_counts_each_version_of_the_last_day_to_the_second() {
    let (alice, bob) = delegated_with_rates(None, Some(2)).await;
    apply(&bob, &agent_key(), &hire("w1")).await.unwrap();
    advance([&alice, &bob], Duration::hours(2));
    apply(&bob, &agent_key(), &hire("w2")).await.unwrap();
    advance([&alice, &bob], Duration::hours(1));
    let error = apply(&bob, &agent_key(), &hire("w3")).await.unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::TooMany,
        "two versions within the day, three hours apart at most"
    );
    advance([&alice, &bob], Duration::hours(21));
    let error = apply(&bob, &agent_key(), &hire("w3")).await.unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::TooMany,
        "the first version is a day old and still counts"
    );
    advance([&alice, &bob], Duration::seconds(1));
    let marked = apply(&bob, &agent_key(), &hire("w3")).await;
    assert!(matches!(marked, Ok(Sent::Marked(_))), "{marked:?}");
}

#[tokio::test]
async fn a_key_that_is_not_the_delegations_or_a_unit_with_none_signs_nothing() {
    let (alice, bob) = delegated(5, 0).await;
    let before = current(&alice).body.version;
    let other = AccountKey::from_seed([0x73; 32]);
    let error = apply(&bob, &other, &hire("worker")).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Forbidden);
    let error = apply_as_agent(
        &bob.node,
        &acme(),
        &id("top"),
        &id("scout"),
        &agent_key(),
        None,
        &hire("worker"),
    )
    .await
    .unwrap_err();
    assert_eq!(error.kind, ErrorKind::NotFound);
    let error = apply_as_agent(
        &bob.node,
        &acme(),
        &id("dev"),
        &id("nobody"),
        &agent_key(),
        None,
        &hire("worker"),
    )
    .await
    .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Forbidden);
    assert_eq!(current(&alice).body.version, before);
}

#[tokio::test]
async fn a_revoke_on_another_node_than_the_roots_suspends_nothing_and_says_so() {
    let (alice, bob) = delegated(5, 0).await;
    let held = suspend_delegations_of_key(&bob.node, &agent_key().public()).unwrap();
    assert_eq!(held.len(), 1);
    assert!(!held[0].is_suspended, "the delegation goes on");
    assert!(bob
        .node
        .store()
        .suspended_unit_keys(&acme())
        .unwrap()
        .is_empty());
    assert!(apply(&bob, &agent_key(), &hire("worker")).await.is_ok());
    assert!(alice
        .node
        .store()
        .suspended_unit_keys(&acme())
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn a_listed_agent_the_key_removes_leaves_the_list_in_the_same_version() {
    let (alice, bob) = delegated(5, 5).await;
    agency_core::reorganize::reorganize(&alice.node, &acme(), &hire("extra")).unwrap();
    let mut listed =
        agency_proto::agent_unit_keys::delegation_of(&current(&alice).body, &id("dev"))
            .unwrap()
            .clone();
    listed.agents.push(id("extra"));
    agency_core::unit_delegations::set_agent_delegation(&alice.node, &acme(), listed).unwrap();
    common::agent_unit::take_from(&alice, &bob).await;
    let Sent::Marked(fired) = apply(&bob, &agent_key(), &fire("extra")).await.unwrap() else {
        panic!("held");
    };
    let kept = agency_proto::agent_unit_keys::delegation_of(&fired.body, &id("dev")).unwrap();
    assert_eq!(
        kept.agents,
        vec![id("scout")],
        "no new delegation from the root first"
    );
    assert_eq!(current(&alice), *fired);
}

fn seat(json: serde_json::Value) -> Reorganization {
    serde_json::from_value(json!({ "seats": [json] })).unwrap()
}

#[tokio::test]
async fn an_agent_adds_and_moves_a_seat_below_its_unit_and_nowhere_else() {
    let (alice, bob) = delegated(5, 0).await;
    let added = seat(json!({ "id": "carol", "label": "Carol", "unit": "dev" }));
    let Sent::Marked(marked) = apply(&bob, &agent_key(), &added).await.unwrap() else {
        panic!("held");
    };
    let unit = |body: &agency_proto::OrgDefinition| body.seat_unit(&body.seats[0]);
    assert_eq!(unit(&marked.body), Some(id("dev")));

    let child: Reorganization = serde_json::from_value(json!({
        "units": [ { "id": "qa", "label": "QA", "parent": "dev" } ],
        "seats": [ { "id": "carol", "unit": "qa" } ],
    }))
    .unwrap();
    let Sent::Marked(moved) = apply(&bob, &agent_key(), &child).await.unwrap() else {
        panic!("held");
    };
    assert_eq!(unit(&moved.body), Some(id("qa")));

    let outside = seat(json!({ "id": "carol", "unit": "top" }));
    let error = apply(&bob, &agent_key(), &outside).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::BadRequest, "{}", error.message);
    assert_eq!(current(&alice), *moved, "nothing was marked");
}
