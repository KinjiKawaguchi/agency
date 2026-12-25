//! A node serves a team only while the org's definition places it on the node's origin (agency#4219): a team the
//! definition moved to another node gets 409 `teamMovedAway`, naming the origin it moved to, and nothing it was sent is
//! applied, while a team the definition never placed here (a definition that lags behind the node's setup) is not
//! served and did not move. A message to an agent and an agent-message notice are refused the same way
//! (`messages.rs`, `agent_messages.rs`).
mod common;

use agency_core::decisions::{accept_envelope, Accepted};
use agency_core::devices::add_device;
use agency_core::orgs::{self, move_team};
use agency_core::outbox::pending;
use agency_core::ErrorKind;
use agency_proto::clock::Duration;
use agency_proto::org::TeamPlace;
use agency_proto::refusal::RefusalCode;
use agency_proto::AccountKey;
use common::{agency_in, alice, id, signed_answer, Running};
use std::sync::{Arc, Mutex};

const ELSEWHERE: &str = "http://127.0.0.1:9";

async fn with_phone() -> (
    Running,
    Arc<Mutex<agency_adapters::memory::MemoryRuntimeState>>,
    AccountKey,
) {
    let (alice, memory) = alice().await;
    let phone = AccountKey::generate();
    add_device(&alice.node, "Phone", &phone.public(), None)
        .await
        .unwrap();
    (alice, memory, phone)
}

async fn lagging_behind(
    place: &str,
) -> (
    Running,
    Arc<Mutex<agency_adapters::memory::MemoryRuntimeState>>,
    AccountKey,
) {
    let (alice, memory) = common::alice_placed_elsewhere(place).await;
    let phone = AccountKey::generate();
    add_device(&alice.node, "Phone", &phone.public(), None)
        .await
        .unwrap();
    (alice, memory, phone)
}

#[tokio::test]
async fn an_envelope_made_after_the_team_moved_away_is_refused_and_applies_nothing() {
    let (alice, memory, phone) = with_phone().await;
    alice.clock.advance(Duration::minutes(1));
    move_team(&alice.node, &id("acme"), &id("app"), ELSEWHERE.into()).unwrap();
    alice.clock.advance(Duration::minutes(1));
    let made_after = signed_answer(&alice, &phone, "r-1", "a");
    let envelope_id = made_after.body.id.clone();

    let refused = accept_envelope(&alice.node, &id("acme"), &id("app"), made_after)
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict, "{refused:?}");
    assert_eq!(refused.code, Some(RefusalCode::TeamMovedAway));
    assert!(refused.message.contains(ELSEWHERE), "{refused:?}");
    assert!(
        memory.lock().unwrap().applied.is_empty(),
        "nothing was applied"
    );
    assert!(!alice.node.store().is_applied(&envelope_id).unwrap());
}

#[tokio::test]
async fn the_refusal_is_a_409_naming_the_origin_on_the_nodes_route() {
    let (alice, _, phone) = with_phone().await;
    alice.clock.advance(Duration::minutes(1));
    move_team(&alice.node, &id("acme"), &id("app"), ELSEWHERE.into()).unwrap();
    alice.clock.advance(Duration::minutes(1));
    let envelope = signed_answer(&alice, &phone, "r-1", "a");
    let response = common::post(
        &alice,
        "/fed/v1/teams/acme/app/envelopes",
        &serde_json::to_value(&envelope).unwrap(),
    )
    .send()
    .await
    .unwrap();
    let (status, said) = common::body(response).await;
    assert_eq!(status, 409, "{said}");
    assert!(
        said["error"].as_str().unwrap().contains(ELSEWHERE),
        "{said}"
    );
}

#[tokio::test]
async fn a_team_the_definition_never_placed_here_is_not_served_and_did_not_move() {
    let (alice, memory, phone) = lagging_behind(ELSEWHERE).await;
    alice.clock.advance(Duration::minutes(1));
    let envelope = signed_answer(&alice, &phone, "r-1", "a");
    let refused = accept_envelope(&alice.node, &id("acme"), &id("app"), envelope)
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::NotFound, "{refused:?}");
    assert!(memory.lock().unwrap().applied.is_empty());
    assert_eq!(
        alice.node.team_moved_to(&id("acme"), &id("app")).unwrap(),
        None,
        "never placed here is no move"
    );
}

#[tokio::test]
async fn a_renamed_own_origin_serves_the_team_once_a_version_places_it_there_and_is_no_move() {
    let (alice, memory, phone) = with_phone().await;
    alice.clock.advance(Duration::minutes(1));
    let renamed = "https://node-renamed.example";
    alice
        .node
        .update_config(|config| config.url = renamed.into())
        .unwrap();
    // The definition still names the origin the node had: that is no longer this node, and no move either.
    assert!(alice.node.hosted(&id("acme"), &id("app")).is_none());
    let envelope = signed_answer(&alice, &phone, "r-1", "a");
    let refused = accept_envelope(&alice.node, &id("acme"), &id("app"), envelope)
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::NotFound, "{refused:?}");
    // A version that writes the new origin for the team serves it again, and is no move.
    alice.clock.advance(Duration::minutes(1));
    move_team(&alice.node, &id("acme"), &id("app"), renamed.into()).unwrap();
    assert_eq!(
        alice.node.team_moved_to(&id("acme"), &id("app")).unwrap(),
        None
    );
    alice.clock.advance(Duration::minutes(1));
    let envelope = signed_answer(&alice, &phone, "r-1", "a");
    let accepted = accept_envelope(&alice.node, &id("acme"), &id("app"), envelope)
        .await
        .unwrap();
    assert_eq!(accepted, Accepted::Applied);
    assert_eq!(memory.lock().unwrap().applied.len(), 1);
}

/// However many times the node's origin changed, the one the team was placed under is still the node's own: a move
/// away from it is a move away from this node.
#[tokio::test]
async fn a_move_away_from_the_first_origin_is_refused_after_many_renames() {
    let (alice, memory, phone) = with_phone().await;
    for n in 0..30 {
        alice
            .node
            .update_config(|config| config.url = format!("https://node-{n}.example"))
            .unwrap();
    }
    alice.clock.advance(Duration::minutes(1));
    move_team(&alice.node, &id("acme"), &id("app"), ELSEWHERE.into()).unwrap();
    alice.clock.advance(Duration::minutes(1));
    let envelope = signed_answer(&alice, &phone, "r-1", "a");

    let refused = accept_envelope(&alice.node, &id("acme"), &id("app"), envelope)
        .await
        .unwrap_err();
    assert_eq!(
        refused.code,
        Some(RefusalCode::TeamMovedAway),
        "{refused:?}"
    );
    assert!(
        memory.lock().unwrap().applied.is_empty(),
        "nothing was applied"
    );
    assert_eq!(
        alice
            .node
            .team_moved_to(&id("acme"), &id("app"))
            .unwrap()
            .as_deref(),
        Some(ELSEWHERE)
    );
}

#[tokio::test]
async fn a_team_that_moved_away_and_came_back_is_served() {
    let (alice, _, phone) = with_phone().await;
    alice.clock.advance(Duration::minutes(1));
    move_team(&alice.node, &id("acme"), &id("app"), ELSEWHERE.into()).unwrap();
    alice.clock.advance(Duration::minutes(1));
    move_team(&alice.node, &id("acme"), &id("app"), alice.url()).unwrap();
    alice.clock.advance(Duration::minutes(1));
    let envelope = signed_answer(&alice, &phone, "r-1", "a");
    let accepted = accept_envelope(&alice.node, &id("acme"), &id("app"), envelope)
        .await
        .unwrap();
    assert_eq!(accepted, Accepted::Applied);
}

#[tokio::test]
async fn the_move_is_in_agency_status_and_said_once_in_the_log() {
    let (alice, _, phone) = with_phone().await;
    alice.clock.advance(Duration::minutes(1));
    move_team(&alice.node, &id("acme"), &id("app"), ELSEWHERE.into()).unwrap();
    alice.clock.advance(Duration::minutes(1));
    for n in 0..2 {
        let envelope = signed_answer(&alice, &phone, "r-1", &format!("a{n}"));
        accept_envelope(&alice.node, &id("acme"), &id("app"), envelope)
            .await
            .unwrap_err();
    }
    let log = std::fs::read_to_string(alice.data_dir().join("logs/node.jsonl")).unwrap_or_default();
    let said = log
        .lines()
        .filter(|line| line.contains("moved to") && line.contains(ELSEWHERE))
        .count();
    assert_eq!(said, 1, "said once for the move, not once for each refusal");

    let mut command = agency_in(&alice.data_dir());
    command.arg("status");
    let output = tokio::task::spawn_blocking(move || command.output().unwrap())
        .await
        .unwrap();
    let printed = String::from_utf8(output.stdout).unwrap();
    assert!(
        printed.contains("team acme/app moved to http://127.0.0.1:9")
            && printed.contains("teamMovedAway"),
        "{printed}"
    );
}

/// The origins the parcels in the outbox go to, sorted.
fn queued_for(alice: &Running) -> Vec<String> {
    let mut to: Vec<String> = pending(&alice.node)
        .unwrap()
        .into_iter()
        .map(|parcel| parcel.to)
        .collect();
    to.sort();
    to.dedup();
    to
}

const OLD_NODE: &str = "http://127.0.0.1:7";

/// alice's org with a second team, `web`, on another node (`OLD_NODE`), and an empty outbox.
fn with_web_on_another_node(alice: &Running) {
    orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id("web"), "web", OLD_NODE.to_owned()),
    )
    .unwrap();
    for parcel in pending(&alice.node).unwrap() {
        alice.node.store().remove_parcel(&parcel.id).unwrap();
    }
}

#[tokio::test]
async fn the_version_that_moves_a_team_is_queued_for_the_node_it_left() {
    let (alice, _, _) = with_phone().await;
    with_web_on_another_node(&alice);
    move_team(&alice.node, &id("acme"), &id("web"), ELSEWHERE.into()).unwrap();
    assert_eq!(
        queued_for(&alice),
        vec![OLD_NODE.to_owned(), ELSEWHERE.to_owned()],
        "the node the team moved to, and the one it left"
    );
    // A team that leaves this node is no reason to send the version to this node.
    move_team(&alice.node, &id("acme"), &id("app"), ELSEWHERE.into()).unwrap();
    assert!(
        !queued_for(&alice).contains(&alice.url()),
        "nothing is queued for this node itself"
    );
}

#[tokio::test]
async fn the_version_that_removes_a_team_is_queued_for_its_node() {
    let (alice, _, _) = with_phone().await;
    with_web_on_another_node(&alice);
    orgs::amend(&alice.node, &id("acme"), |body| {
        assert!(body.drop_team(&id("web")));
        Ok(())
    })
    .unwrap();
    assert_eq!(queued_for(&alice), vec![OLD_NODE.to_owned()]);
}
