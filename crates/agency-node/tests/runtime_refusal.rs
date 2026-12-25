//! A message the team's runtime took and then refused (agency#2762): the runtime says so in its conversation feed, the
//! node moves the message from waiting to refused in its own words, and a member whose home node is elsewhere learns it
//! from the team's node. A refusal never moves a message that was delivered, and the runtime's text is never kept.
mod common;

use agency_core::conversations::{read_runtime, read_team_node, MessageState, RecordEntry};
use agency_core::outbox::deliver_due;
use agency_proto::EnvelopeId;
use common::talk::{delivered, ready, refused, remote, send, written, MESSAGES};
use common::{id, Running};
use reqwest::StatusCode;

const WEB: &str = "/api/orgs/acme/teams/web/messages";

/// The state and the reason of `message` in `running`'s copy of `team`'s conversation.
fn state_of(running: &Running, team: &str, message: &EnvelopeId) -> (MessageState, Option<String>) {
    running
        .node
        .store()
        .conversation(&id("acme"), &id(team))
        .unwrap()
        .into_iter()
        .find_map(|record| match record.entry {
            RecordEntry::Message {
                id, state, reason, ..
            } if &id == message => Some((state, reason)),
            _ => None,
        })
        .expect("the message is kept")
}

#[tokio::test]
async fn a_message_the_runtime_refuses_after_taking_it_is_refused_in_the_nodes_words() {
    let (alice, memory, phone) = ready().await;
    let signed = written(&alice, &phone, "app", "Where are we?");
    assert_eq!(
        send(&alice, MESSAGES, &signed).await.0,
        StatusCode::ACCEPTED
    );
    deliver_due(&alice.node).await.unwrap();
    let message = signed.body.id;
    assert_eq!(
        state_of(&alice, "app", &message).0,
        MessageState::Queued,
        "the runtime took it"
    );
    memory.lock().unwrap().conversation = vec![refused(&alice, &message, "custody")];
    read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();
    assert_eq!(
        state_of(&alice, "app", &message),
        (
            MessageState::Refused,
            Some("the team's runtime refused the message: custody".into())
        )
    );
}

#[tokio::test]
async fn a_reason_word_the_protocol_does_not_list_is_not_kept() {
    let (alice, memory, phone) = ready().await;
    let signed = written(&alice, &phone, "app", "Where are we?");
    assert_eq!(
        send(&alice, MESSAGES, &signed).await.0,
        StatusCode::ACCEPTED
    );
    deliver_due(&alice.node).await.unwrap();
    let message = signed.body.id;
    memory.lock().unwrap().conversation = vec![refused(&alice, &message, "because")];
    read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();
    assert_eq!(
        state_of(&alice, "app", &message),
        (
            MessageState::Refused,
            Some("the team's runtime refused the message".into())
        )
    );
}

#[tokio::test]
async fn a_delivered_message_is_never_refused_after() {
    let (alice, memory, phone) = ready().await;
    let signed = written(&alice, &phone, "app", "Where are we?");
    assert_eq!(
        send(&alice, MESSAGES, &signed).await.0,
        StatusCode::ACCEPTED
    );
    deliver_due(&alice.node).await.unwrap();
    let message = signed.body.id;
    memory.lock().unwrap().conversation = vec![delivered(&alice, &message)];
    read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();
    let late = agency_proto::conversation::ConversationEntry {
        id: "r-2".into(),
        ..refused(&alice, &message, "custody")
    };
    memory.lock().unwrap().conversation = vec![delivered(&alice, &message), late];
    let read = read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();
    assert_eq!(read.dropped, 1, "{read:?}");
    assert_eq!(
        state_of(&alice, "app", &message),
        (MessageState::Delivered, None)
    );
}

#[tokio::test]
async fn a_member_on_another_node_learns_the_refusal_from_the_teams_node() {
    let (alice, bob, memory, phone) = remote().await;
    let signed = written(&alice, &phone, "web", "What I signed");
    assert_eq!(send(&alice, WEB, &signed).await.0, StatusCode::ACCEPTED);
    deliver_due(&alice.node).await.unwrap();
    let message = signed.body.id;
    assert_eq!(
        state_of(&alice, "web", &message).0,
        MessageState::Queued,
        "bob's node took it"
    );
    memory.lock().unwrap().conversation = vec![refused(&alice, &message, "custody")];
    read_runtime(&bob.node, &id("acme"), &id("web"), 0)
        .await
        .unwrap();
    assert_eq!(state_of(&bob, "web", &message).0, MessageState::Refused);
    read_team_node(&alice.node, &id("acme"), &id("web"))
        .await
        .unwrap();
    assert_eq!(
        state_of(&alice, "web", &message),
        (
            MessageState::Refused,
            Some("the team's runtime refused the message: custody".into())
        )
    );
}
