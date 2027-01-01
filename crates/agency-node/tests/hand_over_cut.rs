//! What becomes of a message, and of a decision, whose hand-over to the team's runtime is cut short or fails after the
//! sender's node stopped waiting for it: it reaches the runtime with a later try, and only once.
mod common;

use agency_adapters::memory::{AgentMessageGate, MemoryRuntimeState};
use agency_core::outbox::deliver_due;
use agency_proto::clock::Duration;
use agency_proto::runtime::RuntimeError;
use agency_proto::{AccountKey, EnvelopeId, Message, Signed};
use common::talk::{remote, send, written};
use common::{answer, device, id, joined_bob, post, sign_answer_as, Running, ENVELOPES, TOKEN};
use reqwest::{Client, StatusCode};
use serde_json::json;
use std::sync::{Arc, Mutex};

type Memory = Arc<Mutex<MemoryRuntimeState>>;

const MESSAGES: &str = "/api/orgs/acme/teams/web/messages";

fn later(nodes: [&Running; 2], seconds: i64) {
    for node in nodes {
        node.clock.advance(Duration::seconds(seconds));
    }
}

fn gate(memory: &Memory) -> AgentMessageGate {
    let gate = AgentMessageGate::default();
    memory.lock().unwrap().message_gate = Some((id("web"), gate.clone()));
    gate
}

async fn entered(gate: &AgentMessageGate) {
    let wait = tokio::time::timeout(std::time::Duration::from_secs(10), gate.entered.notified());
    wait.await.expect("the runtime is asked");
}

async fn queued(alice: &Running, phone: &AccountKey) -> Signed<Message> {
    let signed = written(alice, phone, "web", "Where are we?");
    assert_eq!(send(alice, MESSAGES, &signed).await.0, StatusCode::ACCEPTED);
    signed
}

/// How many messages wait in the outbox of `node`.
fn waiting(node: &Running) -> usize {
    node.node.store().pending_parcels().unwrap().len()
}

fn cannot_act() -> Option<RuntimeError> {
    Some(RuntimeError {
        status: 503,
        message: "the harness is busy".into(),
    })
}

/// The first try of the sender's node, still open at the team's node while the runtime holds the message.
fn first_try(bob: &Running, signed: &Signed<Message>) -> tokio::task::JoinHandle<StatusCode> {
    let url = format!("{}/fed/v1/teams/acme/web/messages", bob.url());
    let request = Client::new().post(url).json(signed);
    tokio::spawn(async move { request.send().await.unwrap().status() })
}

#[tokio::test]
async fn a_message_whose_first_try_fails_late_arrives_with_a_later_one() {
    let (alice, bob, memory, phone) = remote().await;
    let gate = gate(&memory);
    let signed = queued(&alice, &phone).await;
    let first = first_try(&bob, &signed);
    entered(&gate).await;

    deliver_due(&alice.node).await.unwrap();
    println!("after the copy: {} waiting", waiting(&alice));
    memory.lock().unwrap().refuses_message = cannot_act();
    gate.release.notify_one();
    assert_eq!(first.await.unwrap(), StatusCode::SERVICE_UNAVAILABLE);

    memory.lock().unwrap().refuses_message = None;
    memory.lock().unwrap().message_gate = None;
    later([&alice, &bob], 60);
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(memory.lock().unwrap().messages.len(), 1);
    assert_eq!(waiting(&alice), 0);
}

#[tokio::test]
async fn a_message_whose_sender_closes_the_connection_arrives_with_a_later_try() {
    let (alice, bob, memory, phone) = remote().await;
    let gate = gate(&memory);
    queued(&alice, &phone).await;
    let node = alice.node.clone();
    let first = tokio::spawn(async move { deliver_due(&node).await.map(|_| ()) });
    entered(&gate).await;
    first.abort();
    let _ = first.await;
    // The team's node notices the closed connection, and lets go of what it was doing for it.
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    gate.release.notify_one();
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    println!(
        "taken by the first try: {}",
        memory.lock().unwrap().messages.len()
    );

    memory.lock().unwrap().message_gate = None;
    later([&alice, &bob], 60);
    deliver_due(&alice.node).await.unwrap();
    println!("after the second: {} waiting", waiting(&alice));
    assert_eq!(memory.lock().unwrap().messages.len(), 1);
}

/// Bob's answer to `r-1` of the team on alice's node.
#[tokio::test]
async fn a_decision_whose_sender_closes_the_connection_is_applied_with_a_later_try() {
    let (alice, memory) = common::alice().await;
    let bob = joined_bob(&alice).await;
    common::for_bob(&alice, &memory, "r-1");
    let key = device(&bob).await;
    agency_core::views::refresh(&bob.node).await.unwrap();
    let gate = AgentMessageGate::default();
    memory.lock().unwrap().decision_gate = Some(gate.clone());
    let signed = sign_answer_as(
        &bob,
        &key,
        "r-1",
        answer("a"),
        EnvelopeId::from_bytes([7; 16]),
    );
    let request = post(&bob, ENVELOPES, &json!({ "envelope": signed }));
    let response = request
        .header("x-agency-token", TOKEN)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::ACCEPTED);
    let node = bob.node.clone();
    let first = tokio::spawn(async move { deliver_due(&node).await.map(|_| ()) });
    entered(&gate).await;
    first.abort();
    let _ = first.await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    gate.release.notify_one();
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    println!(
        "applied by the first try: {}",
        memory.lock().unwrap().applied.len()
    );

    memory.lock().unwrap().decision_gate = None;
    later([&alice, &bob], 60);
    deliver_due(&bob.node).await.unwrap();
    println!("after the second: {} waiting", waiting(&bob));
    assert_eq!(memory.lock().unwrap().applied.len(), 1);
}
