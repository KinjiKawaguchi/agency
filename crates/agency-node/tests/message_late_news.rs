//! What the writer's node makes of news of a message that comes after it ended the message by its own clock: what the
//! team's side says of it holds, in whichever order the node looks at its outbox and reads the team's conversation.
mod common;

use agency_adapters::memory::{AgentMessageGate, MemoryRuntimeState};
use agency_core::conversations::{read_runtime, read_team_node, MessageState, RecordEntry};
use agency_core::outbox::deliver_due;
use agency_proto::clock::Duration;
use agency_proto::conversation::ConversationEntry;
use agency_proto::{Message, Signed};
use common::talk::{delivered, refused, remote, reply, send, written};
use common::{id, Running};
use reqwest::StatusCode;
use std::sync::{Arc, Mutex};

type Memory = Arc<Mutex<MemoryRuntimeState>>;

const MESSAGES: &str = "/api/orgs/acme/teams/web/messages";

/// Alice's message to an agent on bob's node, which her node sent once without hearing how that ended: the runtime took
/// it after she had stopped waiting. Nothing of it was told since.
async fn unheard() -> (Running, Running, Memory, Signed<Message>) {
    let (alice, bob, memory, phone) = remote().await;
    let signed = written(&alice, &phone, "web", "Where are we?");
    assert_eq!(
        send(&alice, MESSAGES, &signed).await.0,
        StatusCode::ACCEPTED
    );
    let gate = AgentMessageGate::default();
    memory.lock().unwrap().message_gate = Some((id("web"), gate.clone()));
    let node = alice.node.clone();
    let first = tokio::spawn(async move { deliver_due(&node).await.map(|_| ()) });
    let wait = tokio::time::timeout(std::time::Duration::from_secs(10), gate.entered.notified());
    wait.await.expect("the runtime is asked");
    first.abort();
    let _ = first.await;
    memory.lock().unwrap().message_gate = None;
    gate.release.notify_one();
    for _ in 0..200 {
        if !memory.lock().unwrap().messages.is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(memory.lock().unwrap().messages.len(), 1, "it was taken");
    (alice, bob, memory, signed)
}

/// Bob's node reads `entry` in its runtime's conversation.
async fn told(bob: &Running, memory: &Memory, entry: ConversationEntry) {
    memory.lock().unwrap().conversation.push(entry);
    let read = read_runtime(&bob.node, &id("acme"), &id("web"), 0).await;
    read.unwrap();
}

/// Alice's computer slept for longer than the message's hour.
fn slept(alice: &Running, bob: &Running) {
    for node in [alice, bob] {
        node.clock.advance(Duration::minutes(90));
    }
}

async fn outbox(alice: &Running) {
    deliver_due(&alice.node).await.unwrap();
}

async fn read(alice: &Running) {
    let read = read_team_node(&alice.node, &id("acme"), &id("web")).await;
    read.unwrap();
}

/// Where the message is at alice's, with why, and the replies kept beside it.
fn shown(alice: &Running) -> (MessageState, Option<String>, usize) {
    let kept = alice.node.store().conversation(&id("acme"), &id("web"));
    let kept = kept.unwrap();
    let message = kept.iter().find_map(|record| match &record.entry {
        RecordEntry::Message { state, reason, .. } => Some((*state, reason.clone())),
        _ => None,
    });
    let (state, reason) = message.unwrap();
    (state, reason, kept.len() - 1)
}

#[tokio::test]
async fn a_reply_that_came_while_the_writers_computer_slept_is_shown_whatever_runs_first() {
    for outbox_first in [true, false] {
        let (alice, bob, memory, signed) = unheard().await;
        told(&bob, &memory, delivered(&alice, &signed.body.id)).await;
        told(&bob, &memory, reply(&alice, "r-1", &signed.body.id)).await;
        slept(&alice, &bob);
        if outbox_first {
            outbox(&alice).await;
            assert_eq!(shown(&alice), (MessageState::Expired, None, 0));
            read(&alice).await;
        } else {
            read(&alice).await;
            outbox(&alice).await;
        }
        assert_eq!(shown(&alice), (MessageState::Delivered, None, 1));
        assert!(alice.node.store().pending_parcels().unwrap().is_empty());
    }
}

/// The runtime tells of a reply and never says that it delivered the message: the reply shows it.
#[tokio::test]
async fn a_reply_alone_shows_that_the_message_arrived() {
    let (alice, bob, memory, signed) = unheard().await;
    slept(&alice, &bob);
    outbox(&alice).await;
    told(&bob, &memory, reply(&alice, "r-1", &signed.body.id)).await;
    read(&alice).await;
    assert_eq!(shown(&alice), (MessageState::Delivered, None, 1));
}

#[tokio::test]
async fn a_refusal_that_is_heard_late_says_why() {
    let (alice, bob, memory, signed) = unheard().await;
    slept(&alice, &bob);
    outbox(&alice).await;
    told(&bob, &memory, refused(&alice, &signed.body.id, "custody")).await;
    read(&alice).await;
    let (state, reason, _) = shown(&alice);
    assert_eq!(state, MessageState::Refused);
    assert!(reason.unwrap().ends_with(": custody"));
}

/// Nobody took it: it is ended once, and no later pass or read brings it back.
#[tokio::test]
async fn a_message_that_never_arrived_stays_expired() {
    let (alice, bob, memory, phone) = remote().await;
    let signed = written(&alice, &phone, "web", "Where are we?");
    assert_eq!(
        send(&alice, MESSAGES, &signed).await.0,
        StatusCode::ACCEPTED
    );
    slept(&alice, &bob);
    for _ in 0..3 {
        outbox(&alice).await;
        read(&alice).await;
        assert_eq!(shown(&alice), (MessageState::Expired, None, 0));
        slept(&alice, &bob);
    }
    assert!(memory.lock().unwrap().messages.is_empty());
}

/// A try was refused within the hour, and an earlier one had reached the agent. The browser sends again what it has no
/// answer for.
#[tokio::test]
async fn the_same_message_sent_again_is_answered_as_what_is_known_of_it() {
    for news in ["none", "delivered", "reply"] {
        let (alice, bob, memory, signed) = unheard().await;
        let given_up = alice.node.store().pending_parcels().unwrap().remove(0);
        alice.node.store().refuse_parcel(&given_up).unwrap();
        alice.node.store().remove_parcel(&given_up.id).unwrap();
        match news {
            "delivered" => told(&bob, &memory, delivered(&alice, &signed.body.id)).await,
            "reply" => told(&bob, &memory, reply(&alice, "r-1", &signed.body.id)).await,
            _ => {}
        }
        read(&alice).await;
        let (status, _) = send(&alice, MESSAGES, &signed).await;
        assert_eq!(
            status == StatusCode::CONFLICT,
            news == "none",
            "{news}: {status}"
        );
    }
}
