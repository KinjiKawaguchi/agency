//! The home node keeps or relays a decision signed by one of its account's devices only while the envelope is fresh
//! (`Envelope::is_fresh`: at most seven days old, at most five minutes ahead of the node's clock). For a team on
//! another node no check of the team's node runs before the envelope is queued, so this check is what keeps an
//! expired decision out of the outbox and the decision log (`signed_decisions::check_signed`). The age bounds
//! themselves are proved by the Kani harnesses of `agency-proto` (`proofs/expiry.rs`).
mod common;

use agency_core::client::decision_log;
use agency_core::decisions::{Decided, DecisionNote};
use agency_core::outbox::pending;
use agency_core::signed_decisions::decide_signed;
use agency_core::ErrorKind;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::refusal::RefusalCode;
use agency_proto::{AccountKey, Envelope, EnvelopeId, EnvelopeKind, Kind, Signed};
use common::{alice, answer, body, device, id, joined_bob, post, Running, ENVELOPES, TOKEN};
use reqwest::StatusCode;
use serde_json::json;

/// Bob, a member whose node does not run acme/app (alice's does), and his device; r-1 is for him to decide.
async fn bob_elsewhere() -> (Running, Running, AccountKey) {
    let (alice, memory) = alice().await;
    let bob = joined_bob(&alice).await;
    common::for_bob(&alice, &memory, "r-1");
    assert!(!bob.node.runs_here(&id("acme"), &id("app")));
    let key = device(&bob).await;
    (alice, bob, key)
}

/// Bob's answer to r-1 in acme/app, signed by `key` with the time `at`.
fn answer_at(bob: &Running, key: &AccountKey, at: OffsetDateTime) -> Signed<Envelope> {
    let body = Envelope {
        id: EnvelopeId::from_bytes([7; 16]),
        kind: EnvelopeKind::Answer,
        org: id("acme"),
        team: id("app"),
        target: "r-1".into(),
        payload: answer("a"),
        account: bob.node.account(),
        at: clock::format_millis(at),
    };
    Signed::sign(Kind::Envelope, body, key.public().device_id(), key).unwrap()
}

async fn decide_by_cli(bob: &Running, signed: Signed<Envelope>) -> agency_core::Result<Decided> {
    let (acme, app) = (id("acme"), id("app"));
    let account = bob.node.account();
    decide_signed(
        &bob.node,
        &account,
        &acme,
        &app,
        signed,
        DecisionNote::default(),
    )
    .await
}

fn assert_nothing_kept(bob: &Running) {
    assert!(pending(&bob.node).unwrap().is_empty(), "nothing is queued");
    assert!(
        decision_log(&bob.node, None).unwrap().entries.is_empty(),
        "nothing is logged"
    );
}

fn assert_expired(refused: &agency_core::Error) {
    assert_eq!(refused.kind, ErrorKind::BadRequest, "{refused:?}");
    assert_eq!(
        refused.code,
        Some(RefusalCode::EnvelopeExpired),
        "{refused:?}"
    );
}

/// Property: an envelope a second past its seven days is refused as expired before anything is queued or logged.
#[tokio::test]
async fn the_home_node_refuses_an_expired_decision_for_a_team_on_another_node_before_queueing_it() {
    let (_alice, bob, key) = bob_elsewhere().await;
    let signed = answer_at(&bob, &key, bob.node.now());
    bob.clock.advance(Duration::days(7) + Duration::seconds(1));

    assert_expired(&decide_by_cli(&bob, signed).await.unwrap_err());

    assert_nothing_kept(&bob);
}

/// Property: an envelope signed more than five minutes ahead of the node's clock is refused the same way.
#[tokio::test]
async fn the_home_node_refuses_a_decision_signed_too_far_ahead_for_a_team_on_another_node() {
    let (_alice, bob, key) = bob_elsewhere().await;
    let ahead = bob.node.now() + Duration::minutes(5) + Duration::seconds(1);

    assert_expired(
        &decide_by_cli(&bob, answer_at(&bob, &key, ahead))
            .await
            .unwrap_err(),
    );

    assert_nothing_kept(&bob);
}

/// Property: a client's decision through the Client API is refused as expired too, with the code a client reads,
/// and nothing of it is kept.
#[tokio::test]
async fn a_clients_expired_decision_for_a_team_on_another_node_is_refused_and_not_kept() {
    let (_alice, bob, key) = bob_elsewhere().await;
    let signed = answer_at(&bob, &key, bob.node.now());
    bob.clock.advance(Duration::days(7) + Duration::seconds(1));

    let (status, refusal) = body(
        post(&bob, ENVELOPES, &json!({ "envelope": signed }))
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST, "{refusal}");
    assert_eq!(refusal["code"], "envelopeExpired", "{refusal}");
    assert_nothing_kept(&bob);
}

/// The boundary the check keeps: on the last second of its seven days the envelope is still relayed and logged.
#[tokio::test]
async fn a_decision_on_the_last_second_of_its_seven_days_is_relayed_to_the_team_on_another_node() {
    let (_alice, bob, key) = bob_elsewhere().await;
    let signed = answer_at(&bob, &key, bob.node.now());
    bob.clock.advance(Duration::days(7));

    assert_eq!(
        decide_by_cli(&bob, signed).await.unwrap(),
        Decided::Delivered
    );

    assert_eq!(decision_log(&bob.node, None).unwrap().entries.len(), 1);
}
