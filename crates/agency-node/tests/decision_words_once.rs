//! A decision whose first hand-over took effect and got no answer in time: after the next try it stands there once.
mod common;

use agency_adapters::memory::MemoryRuntimeState;
use agency_core::outbox::deliver_due;
use agency_core::pending_root;
use agency_proto::clock::Duration;
use agency_proto::{AccountKey, EnvelopeId, Payload, Signed};
use common::{alice, for_bob, hardware_device, id, joined_bob, post, sign_answer_as, Running};
use common::{ENVELOPES, TOKEN};
use reqwest::StatusCode;
use serde_json::json;
use std::sync::{Arc, Mutex};

/// A reply in words, which picks no option: a request may go on waiting for its addressee after it.
fn words() -> Payload {
    Payload {
        text: "Please show me both".into(),
        choice: None,
        seen: None,
    }
}

async fn kept_by(node: &Running, signed: &Signed<agency_proto::Envelope>) {
    let request = post(node, ENVELOPES, &json!({ "envelope": signed }));
    let response = request.header("x-agency-token", TOKEN).send().await;
    assert_eq!(response.unwrap().status(), StatusCode::ACCEPTED);
}

/// Every try that `from`'s outbox makes within the next minutes, with the clocks of `nodes` moved on together.
async fn tried_for_minutes(from: &Running, nodes: &[&Running]) {
    for _ in 0..5 {
        deliver_due(&from.node).await.unwrap();
        for node in nodes {
            node.clock.advance(Duration::minutes(1));
        }
    }
}

/// A phone of bob's, whose key alice's node (the org's root) signs into the definition and sends to his.
async fn phone_of_bob(alice: &Running, bob: &Running) -> AccountKey {
    let key = hardware_device(bob).await;
    let held = pending_root::waiting(&alice.node).unwrap();
    let ids: Vec<String> = held.into_iter().map(|one| one.id).collect();
    alice.root_keys.ask_presence(true);
    pending_root::sign_held(&alice.node, &id("acme"), &ids)
        .await
        .unwrap();
    deliver_due(&alice.node).await.unwrap();
    key
}

/// How often the words stand in the request.
fn times(memory: &Arc<Mutex<MemoryRuntimeState>>) -> usize {
    memory.lock().unwrap().applied.len()
}

#[tokio::test]
async fn words_for_a_team_on_this_node_stand_there_once_when_the_first_answer_was_late() {
    let (alice, memory) = alice().await;
    let key = hardware_device(&alice).await;
    memory.lock().unwrap().decide_answers_lost = 1;
    let signed = sign_answer_as(
        &alice,
        &key,
        "r-1",
        words(),
        EnvelopeId::from_bytes([7; 16]),
    );
    kept_by(&alice, &signed).await;
    tried_for_minutes(&alice, &[&alice]).await;
    assert_eq!(times(&memory), 1);
}

#[tokio::test]
async fn words_for_a_team_on_another_node_stand_there_once_when_the_first_answer_was_late() {
    let (alice, memory) = alice().await;
    let bob = joined_bob(&alice).await;
    for_bob(&alice, &memory, "r-1");
    let key = phone_of_bob(&alice, &bob).await;
    agency_core::views::refresh(&bob.node).await.unwrap();
    memory.lock().unwrap().decide_answers_lost = 1;
    let signed = sign_answer_as(&bob, &key, "r-1", words(), EnvelopeId::from_bytes([8; 16]));
    kept_by(&bob, &signed).await;
    tried_for_minutes(&bob, &[&alice, &bob]).await;
    assert_eq!(times(&memory), 1);
}
