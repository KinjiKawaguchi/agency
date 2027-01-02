//! How a message ends whose writer and team are on one node: whatever cut its way short, the conversation says what became
//! of it, and a message that the runtime took is never said to be lost.
mod common;

use agency_adapters::memory::AgentMessageGate;
use agency_core::conversations::{accept_message, read_runtime, ConversationRecord};
use agency_core::conversations::{MessageState, RecordEntry};
use agency_core::outbox::{deliver_due, LOCAL_TRIES};
use agency_core::unseen::Asker;
use agency_proto::clock::Duration;
use agency_proto::runtime::RuntimeError;
use agency_proto::{Message, Signed};
use common::talk::{delivered, ready, reply, send, written, Memory, MESSAGES};
use common::{id, Running};
use reqwest::StatusCode;

/// Alice's node with a message that she wrote to an agent of her team there, still in the outbox.
async fn queued() -> (Running, Memory, Signed<Message>) {
    let (alice, memory, phone) = ready().await;
    let signed = written(&alice, &phone, "app", "Where are we?");
    assert_eq!(
        send(&alice, MESSAGES, &signed).await.0,
        StatusCode::ACCEPTED
    );
    (alice, memory, signed)
}

/// The node stopped while its runtime had the message in hand.
async fn cut_short() -> (Running, Memory, Signed<Message>) {
    let (alice, memory, signed) = queued().await;
    let gate = AgentMessageGate::default();
    memory.lock().unwrap().message_gate = Some((id("app"), gate.clone()));
    let (node, copy) = (alice.node.clone(), signed.clone());
    let work = tokio::spawn(async move {
        accept_message(&node, &id("acme"), &id("app"), copy, Asker::Owner).await
    });
    let wait = tokio::time::timeout(std::time::Duration::from_secs(10), gate.entered.notified());
    wait.await.expect("the runtime is asked");
    work.abort();
    assert!(work.await.is_err(), "it never ended");
    memory.lock().unwrap().message_gate = None;
    assert_eq!(state(&alice), (MessageState::Queued, None));
    (alice, memory, signed)
}

/// The one entry of the conversation.
fn entry(alice: &Running) -> ConversationRecord {
    let store = alice.node.store();
    let kept = store.conversation(&id("acme"), &id("app")).unwrap();
    let [one] = kept.try_into().expect("one entry");
    one
}

/// Where the one message of the conversation is, and why.
fn state(alice: &Running) -> (MessageState, Option<String>) {
    match entry(alice).entry {
        RecordEntry::Message { state, reason, .. } => (state, reason),
        other => panic!("no message: {other:?}"),
    }
}

fn waiting(alice: &Running) -> usize {
    alice.node.store().pending_parcels().unwrap().len()
}

#[tokio::test]
async fn a_message_cut_short_ends_with_its_hour() {
    let (alice, memory, _) = cut_short().await;
    alice.clock.advance(Duration::minutes(61));
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(state(&alice), (MessageState::Expired, None));
    assert_eq!(waiting(&alice), 0);
    assert!(memory.lock().unwrap().messages.is_empty());
}

/// The runtime tells that it delivered the message, and the agent's reply to it. Answers how many entries are kept then.
async fn told_late(alice: &Running, memory: &Memory, signed: &Signed<Message>) -> usize {
    let (news, answer) = (
        delivered(alice, &signed.body.id),
        reply(alice, "r-1", &signed.body.id),
    );
    memory.lock().unwrap().conversation.extend([news, answer]);
    read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();
    let kept = alice.node.store().conversation(&id("acme"), &id("app"));
    kept.unwrap().len()
}

/// The runtime had taken it before the node stopped, and tells so after its hour.
#[tokio::test]
async fn a_message_cut_short_that_arrived_all_the_same_is_shown_with_its_reply() {
    let (alice, memory, signed) = cut_short().await;
    alice.clock.advance(Duration::minutes(61));
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(state(&alice), (MessageState::Expired, None));
    assert_eq!(told_late(&alice, &memory, &signed).await, 2);
    let kept = alice.node.store().conversation(&id("acme"), &id("app"));
    assert!(kept.unwrap().iter().any(|record| matches!(
        &record.entry,
        RecordEntry::Message {
            state: MessageState::Delivered,
            ..
        }
    )));
}

/// The node knows that its runtime never had this one, so nothing the runtime tells of it is believed.
#[tokio::test]
async fn what_a_runtime_tells_of_a_message_it_was_never_given_is_dropped() {
    let (alice, memory, signed) = queued().await;
    alice.clock.advance(Duration::minutes(61));
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(told_late(&alice, &memory, &signed).await, 1);
    assert_eq!(state(&alice), (MessageState::Expired, None));
}

#[tokio::test]
async fn a_message_cut_short_whose_agent_is_gone_is_refused() {
    let (alice, memory, _) = cut_short().await;
    memory.lock().unwrap().people = vec![];
    deliver_due(&alice.node).await.unwrap();
    let (state, reason) = state(&alice);
    assert_eq!(state, MessageState::Refused);
    assert!(reason.unwrap().contains("no agent of this team"));
    assert_eq!(waiting(&alice), 0);
}

/// Every try that the outbox makes, each once it is due.
async fn all_tries(alice: &Running) {
    for _ in 0..LOCAL_TRIES {
        assert_eq!(waiting(alice), 1);
        deliver_due(&alice.node).await.unwrap();
        alice.clock.advance(Duration::minutes(3));
    }
    assert_eq!(waiting(alice), 0);
}

#[tokio::test]
async fn a_message_whose_tries_run_out_is_refused_with_why() {
    for (alice, memory, _) in [queued().await, cut_short().await] {
        memory.lock().unwrap().refuses_message = Some(RuntimeError {
            status: 503,
            message: "the harness is busy".into(),
        });
        all_tries(&alice).await;
        let (state, reason) = state(&alice);
        assert_eq!(state, MessageState::Refused);
        assert!(reason.unwrap().contains("did not take it after"));
    }
}

#[tokio::test]
async fn a_message_that_was_told_as_refused_is_not_handed_over_after_a_stop() {
    let (alice, memory, _) = queued().await;
    let parcel = alice.node.store().pending_parcels().unwrap().remove(0);
    memory.lock().unwrap().refuses_message = Some(RuntimeError {
        status: 503,
        message: "the harness is busy".into(),
    });
    all_tries(&alice).await;
    let told = state(&alice);
    assert_eq!(told.0, MessageState::Refused);

    // The node stopped before its outbox let the message go, and the runtime takes messages again.
    alice.node.store().put_parcel(&parcel).unwrap();
    memory.lock().unwrap().refuses_message = None;
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(
        (memory.lock().unwrap().messages.len(), waiting(&alice)),
        (0, 0)
    );
    assert_eq!(state(&alice), told);
}

/// The node stopped after the runtime took the message, before the outbox let it go.
#[tokio::test]
async fn a_message_the_runtime_took_is_not_said_to_be_lost() {
    for is_noted in [false, true] {
        let (alice, memory, signed) = queued().await;
        let parcel = alice.node.store().pending_parcels().unwrap().remove(0);
        if is_noted {
            deliver_due(&alice.node).await.unwrap();
            alice.node.store().put_parcel(&parcel).unwrap();
            // Its id is gone from the record, as after the replay window.
            let store = alice.node.store();
            store.forget_message_taken(&signed.body.id).unwrap();
        } else {
            let (acme, app) = (id("acme"), id("app"));
            accept_message(&alice.node, &acme, &app, signed, Asker::Owner)
                .await
                .unwrap();
        }
        let before = entry(&alice);
        alice.clock.advance(Duration::minutes(61));
        deliver_due(&alice.node).await.unwrap();
        assert_eq!(entry(&alice), before);
        assert_eq!(memory.lock().unwrap().messages.len(), 1);
    }
}

#[tokio::test]
async fn a_duplicate_notes_who_has_the_message() {
    let (alice, memory, signed) = queued().await;
    let (acme, app) = (id("acme"), id("app"));
    accept_message(&alice.node, &acme, &app, signed, Asker::Owner)
        .await
        .unwrap();
    assert_eq!(entry(&alice).handed, None);
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(entry(&alice).handed.unwrap().node, alice.node.url());
    assert_eq!(memory.lock().unwrap().messages.len(), 1);
}
