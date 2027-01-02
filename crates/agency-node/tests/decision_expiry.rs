//! What a decision is told as when its 7 days, or its tries for a team on this node, end before its way did: as expired or
//! not taken only when no try can have acted, else as one of which nobody can know whether it took effect.
mod common;

use agency_adapters::memory::{AgentMessageGate, MemoryRuntimeState};
use agency_core::decisions::accept_envelope;
use agency_core::outbox::{deliver_due, Parcel, EXPIRED_REASON};
use agency_proto::client::DecisionState;
use agency_proto::clock::Duration;
use agency_proto::runtime::RuntimeError;
use agency_proto::{Envelope, EnvelopeId, Signed};
use common::{
    alice, answer, device, for_bob, id, joined_bob, post, sign_answer, sign_answer_as, Running,
    ENVELOPES, TOKEN,
};
use reqwest::StatusCode;
use serde_json::json;
use std::sync::{Arc, Mutex};

type Memory = Arc<Mutex<MemoryRuntimeState>>;

const NOT_KNOWN: &str = "envelopeCutShort";

async fn sent_by(node: &Running, signed: &Signed<Envelope>) {
    let request = post(node, ENVELOPES, &json!({ "envelope": signed }));
    let response = request.header("x-agency-token", TOKEN).send().await;
    assert_eq!(response.unwrap().status(), StatusCode::ACCEPTED);
}

/// Bob's answer to a request of alice's team, in his node's outbox.
async fn on_its_way() -> (Running, Running, Memory) {
    let (alice, memory) = alice().await;
    let bob = joined_bob(&alice).await;
    for_bob(&alice, &memory, "r-1");
    let key = device(&bob).await;
    agency_core::views::refresh(&bob.node).await.unwrap();
    let id = EnvelopeId::from_bytes([7; 16]);
    sent_by(&bob, &sign_answer_as(&bob, &key, "r-1", answer("a"), id)).await;
    (alice, bob, memory)
}

fn parcel(node: &Running) -> Parcel {
    node.node.store().pending_parcels().unwrap().remove(0)
}

/// The runtime is given the decision and holds it, and whoever sent it is gone before the answer.
async fn stopped_while_handing_over(sender: &Running, memory: &Memory) {
    let gate = AgentMessageGate::default();
    memory.lock().unwrap().decision_gate = Some(gate.clone());
    let node = sender.node.clone();
    let work = tokio::spawn(async move { deliver_due(&node).await.map(|_| ()) });
    let wait = tokio::time::timeout(std::time::Duration::from_secs(10), gate.entered.notified());
    wait.await.expect("the runtime is asked");
    work.abort();
    let _ = work.await;
}

/// How the last decision of `node` ended: its sentence, and its code.
fn end(node: &Running) -> (String, Option<String>) {
    assert!(node.node.store().pending_parcels().unwrap().is_empty());
    let log = agency_core::client::decision_log(&node.node, None).unwrap();
    match log.entries.into_iter().next().unwrap().state {
        DecisionState::Refused { message, code } => (message, code),
        other => panic!("not ended: {other:?}"),
    }
}

async fn after_its_days(node: &Running) -> (String, Option<String>) {
    node.clock.advance(Duration::days(8));
    deliver_due(&node.node).await.unwrap();
    end(node)
}

fn failure(message: &str) -> Option<RuntimeError> {
    Some(RuntimeError {
        status: 503,
        message: message.into(),
    })
}

#[tokio::test]
async fn a_decision_whose_sender_stopped_while_handing_it_over_does_not_expire() {
    let (_alice, bob, memory) = on_its_way().await;
    stopped_while_handing_over(&bob, &memory).await;
    assert_eq!(after_its_days(&bob).await.1.as_deref(), Some(NOT_KNOWN));
}

#[tokio::test]
async fn a_decision_whose_answer_was_lost_does_not_expire() {
    let (_alice, bob, memory) = on_its_way().await;
    memory.lock().unwrap().decision_gate = Some(AgentMessageGate::default());
    deliver_due(&bob.node).await.unwrap();
    assert!(parcel(&bob).is_handed_over, "its sender stopped waiting");
    assert_eq!(after_its_days(&bob).await.1.as_deref(), Some(NOT_KNOWN));
}

#[tokio::test]
async fn a_decision_expires_when_every_try_was_answered_and_none_can_have_acted() {
    let stalled = format!("{} 20 seconds", RuntimeError::STALL_PREFIX);
    for (said, code) in [
        ("the harness is busy", None),
        (stalled.as_str(), Some(NOT_KNOWN)),
    ] {
        let (_alice, bob, memory) = on_its_way().await;
        memory.lock().unwrap().refuses_decision = failure(said);
        deliver_due(&bob.node).await.unwrap();
        let (message, told) = after_its_days(&bob).await;
        assert_eq!(told.as_deref(), code, "{said}");
        assert_eq!(message == EXPIRED_REASON, code.is_none(), "{message}");
    }
}

#[tokio::test]
async fn a_later_answer_does_not_take_back_that_a_try_was_handed_over() {
    let (_alice, bob, memory) = on_its_way().await;
    memory.lock().unwrap().refuses_decision =
        failure(&format!("{} 20 seconds", RuntimeError::STALL_PREFIX));
    deliver_due(&bob.node).await.unwrap();
    memory.lock().unwrap().refuses_decision = failure("the harness is busy");
    bob.clock.advance(Duration::minutes(1));
    deliver_due(&bob.node).await.unwrap();
    assert_eq!(after_its_days(&bob).await.1.as_deref(), Some(NOT_KNOWN));
}

/// The team's node no longer knows the id: that it refuses the age says nothing of a try.
#[tokio::test]
async fn a_node_that_finds_the_decision_too_old_does_not_say_what_became_of_a_try() {
    for was_handed_over in [false, true] {
        let (alice, bob, memory) = on_its_way().await;
        if was_handed_over {
            stopped_while_handing_over(&bob, &memory).await;
        }
        alice.clock.advance(Duration::days(8));
        alice
            .node
            .store()
            .forget_applied(&EnvelopeId::from_bytes([7; 16]))
            .unwrap();
        deliver_due(&bob.node).await.unwrap();
        let (message, code) = end(&bob);
        assert_eq!(code.is_some(), was_handed_over, "{message}");
    }
}

/// What answers in place of the team's node: 403 with this body.
async fn refusing_with(body: &'static str) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let app = axum::Router::new()
        .fallback(move || async move { (axum::http::StatusCode::FORBIDDEN, body) });
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    origin
}

/// A proxy in front of the team's node refuses in its own way: that says nothing of the try before it.
#[tokio::test]
async fn a_refusal_that_no_node_wrote_does_not_say_what_became_of_a_try() {
    let (proxy, node) = ("<h1>Forbidden</h1>", r#"{"error":"not yours"}"#);
    for (said, is_handed_over, code) in [
        (proxy, true, Some(NOT_KNOWN)),
        (proxy, false, None),
        (node, true, None),
    ] {
        let (_alice, bob, _) = on_its_way().await;
        let parcel = Parcel {
            to: refusing_with(said).await,
            is_handed_over,
            ..parcel(&bob)
        };
        bob.node.store().put_parcel(&parcel).unwrap();
        deliver_due(&bob.node).await.unwrap();
        let (message, told) = end(&bob);
        assert_eq!(told.as_deref(), code, "{said} {is_handed_over}: {message}");
    }
}

/// The node was put to sleep between two tries for its own team.
#[tokio::test]
async fn a_decision_of_a_team_here_expires_only_when_its_runtime_answered() {
    let stalled = format!("{} 20 seconds", RuntimeError::STALL_PREFIX);
    for (said, code) in [
        ("the harness is busy", None),
        (stalled.as_str(), Some(NOT_KNOWN)),
    ] {
        let (alice, memory) = alice().await;
        let key = device(&alice).await;
        sent_by(&alice, &sign_answer(&alice, &key, "r-1", answer("a"))).await;
        memory.lock().unwrap().refuses_decision = failure(said);
        deliver_due(&alice.node).await.unwrap();
        let (_, told) = after_its_days(&alice).await;
        assert_eq!(told.as_deref(), code, "{said}");
    }
}

/// The node was away for longer than it keeps an id, and applied another decision before its outbox ran.
#[tokio::test]
async fn a_decision_of_a_team_here_whose_id_is_gone_does_not_expire() {
    let (mut alice, memory) = alice().await;
    let key = device(&alice).await;
    sent_by(&alice, &sign_answer(&alice, &key, "r-1", answer("a"))).await;
    stopped_while_handing_over(&alice, &memory).await;
    alice.restart().await;
    memory.lock().unwrap().decision_gate = None;
    alice.clock.advance(Duration::days(8));
    let other = EnvelopeId::from_bytes([9; 16]);
    let other = sign_answer_as(&alice, &key, "r-1", answer("b"), other);
    accept_envelope(&alice.node, &id("acme"), &id("app"), other)
        .await
        .unwrap();
    let one = EnvelopeId::try_from(parcel(&alice).id).unwrap();
    assert!(
        !alice.node.store().is_applied(&one).unwrap(),
        "its id is gone"
    );

    deliver_due(&alice.node).await.unwrap();
    assert_eq!(end(&alice).1.as_deref(), Some(NOT_KNOWN));
}

/// Alice's answer for her own team, in her node's outbox.
async fn kept_here() -> (Running, Memory, Signed<Envelope>) {
    let (alice, memory) = alice().await;
    let key = device(&alice).await;
    let signed = sign_answer(&alice, &key, "r-1", answer("a"));
    sent_by(&alice, &signed).await;
    (alice, memory, signed)
}

/// Tries until the outbox lets the decision go, and says how it ended.
async fn after_its_tries(node: &Running) -> (String, Option<String>) {
    for _ in 0..7 {
        deliver_due(&node.node).await.unwrap();
        node.clock.advance(Duration::hours(2));
    }
    end(node)
}

/// A command beside the node is interrupted after the runtime took the decision: the node's outbox knows of no try.
async fn interrupted_beside(node: &Running, memory: &Memory, signed: Signed<Envelope>) {
    let gate = AgentMessageGate::default();
    memory.lock().unwrap().decision_gate = Some(gate.clone());
    let at = node.node.clone();
    let beside = tokio::spawn(async move {
        let accepted = accept_envelope(&at, &id("acme"), &id("app"), signed).await;
        accepted.map(|_| ())
    });
    let wait = tokio::time::timeout(std::time::Duration::from_secs(10), gate.entered.notified());
    wait.await.expect("the runtime is asked");
    beside.abort();
    let _ = beside.await;
    memory.lock().unwrap().decision_gate = None;
    assert!(!parcel(node).is_handed_over);
}

#[tokio::test]
async fn a_decision_in_the_hands_of_another_process_is_not_told_as_not_taken() {
    let (alice, memory, signed) = kept_here().await;
    interrupted_beside(&alice, &memory, signed).await;
    assert_eq!(after_its_tries(&alice).await.1.as_deref(), Some(NOT_KNOWN));
    assert!(memory.lock().unwrap().applied.is_empty(), "no second try");
}

#[tokio::test]
async fn a_decision_another_process_left_does_not_expire_when_the_node_starts_again() {
    let (mut alice, memory, signed) = kept_here().await;
    interrupted_beside(&alice, &memory, signed).await;
    alice.restart().await;
    assert_eq!(after_its_days(&alice).await.1.as_deref(), Some(NOT_KNOWN));
}

/// The first try's end counts as much as the last one's.
#[tokio::test]
async fn a_decision_of_a_team_here_is_told_as_not_taken_only_when_its_runtime_answered_each_try() {
    let stalled = format!("{} 20 seconds", RuntimeError::STALL_PREFIX);
    let busy = "the harness is busy";
    for (first, then, code) in [
        (busy, busy, None),
        (stalled.as_str(), busy, Some(NOT_KNOWN)),
        (busy, stalled.as_str(), Some(NOT_KNOWN)),
    ] {
        let (alice, memory, _) = kept_here().await;
        memory.lock().unwrap().refuses_decision = failure(first);
        for _ in 0..6 {
            deliver_due(&alice.node).await.unwrap();
            alice.clock.advance(Duration::hours(2));
            if first != busy {
                memory.lock().unwrap().refuses_decision = failure(then);
            }
        }
        memory.lock().unwrap().refuses_decision = failure(then);
        deliver_due(&alice.node).await.unwrap();
        let (message, told) = end(&alice);
        assert_eq!(told.as_deref(), code, "{first}, {then}");
        assert_eq!(message.contains("did not take it after"), code.is_none());
    }
}

/// The node stopped while it handed the decision over, and its record of ids cannot be read when it starts.
#[tokio::test]
async fn a_decision_of_a_team_here_whose_record_cannot_be_read_is_not_told_as_not_taken() {
    let (mut alice, memory, _) = kept_here().await;
    stopped_while_handing_over(&alice, &memory).await;
    std::fs::write(alice.data_dir().join("applied.json"), "{ not a record").unwrap();
    alice.restart().await;
    memory.lock().unwrap().decision_gate = None;
    assert_eq!(after_its_tries(&alice).await.1.as_deref(), Some(NOT_KNOWN));
    assert!(memory.lock().unwrap().applied.is_empty(), "no second try");
}
