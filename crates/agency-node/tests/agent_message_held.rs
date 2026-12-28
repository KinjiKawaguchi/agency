//! An agent message that looks as if it holds a secret (agency#1947): the sender's node holds it back before it keeps
//! it, so it reaches no other node, no copy and no runtime, and tells the agent to write it again without the secret;
//! the node of the addressee's team does not hand one on either, should a sender's node have let it through.
mod common;

use agency_core::agent_messages::{send, Outgoing, Sent, SentRecord, SentState};
use agency_core::error::ErrorKind;
use agency_core::read_auth::sign_request_for_peer;
use agency_core::routes;
use agency_proto::agent_message::MessageFromAgent;
use agency_proto::EnvelopeId;
use common::talk::two_teams;
use common::{body, id, post, Running, TOKEN};
use reqwest::StatusCode;
use serde_json::json;

const SECRET: &str = "Push with ghp_0123456789abcdefghijABCDEFGHIJ012345 for now.";

fn review(text: &str) -> Outgoing {
    Outgoing {
        from_team: id("web"),
        from: "reviewer".into(),
        team: id("app"),
        to: "author".into(),
        text: text.into(),
        in_reply_to: None,
    }
}

fn log_of(running: &Running) -> String {
    std::fs::read_to_string(running.data_dir().join("logs/node.jsonl")).unwrap_or_default()
}

#[tokio::test]
async fn an_agent_message_that_looks_secret_is_held_back_and_kept_nowhere() {
    let (_alice, app, bob, _) = two_teams().await;
    let refused = send(&bob.node, &id("acme"), review(SECRET))
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::BadRequest);
    assert!(
        refused.message.contains("held back") && refused.message.contains("without the secret"),
        "{}",
        refused.message
    );
    assert!(bob
        .node
        .store()
        .agent_messages_sent(&id("acme"))
        .unwrap()
        .is_empty());
    assert!(app.lock().unwrap().agent_messages.is_empty());
    let log = log_of(&bob);
    assert!(log.contains("was held back"), "{log}");
    assert!(!log.contains("ghp_"), "the text is in no log");

    let sent = send(
        &bob.node,
        &id("acme"),
        review("Push once the token is rotated."),
    )
    .await
    .unwrap();
    assert!(matches!(sent, Sent::Taken(_)), "{sent:?}");
}

#[tokio::test]
async fn message_agent_tells_the_agent_its_message_was_held_back() {
    let (_alice, app, bob, _) = two_teams().await;
    let path = "/api/orgs/acme/teams/web/agents/reviewer/agent-messages";
    let written = json!({ "team": "app", "to": "author", "text": SECRET });
    let (status, said) = body(
        post(&bob, path, &written)
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    let reason = said["error"].as_str().unwrap();
    assert!(reason.contains("looked as if it held a secret"), "{reason}");
    assert!(!reason.contains("ghp_"), "{reason}");
    assert!(app.lock().unwrap().agent_messages.is_empty());
}

/// A sender's node that does not hold such a message back serves it: the addressee's node reads it back, refuses it,
/// and its runtime never has it.
#[tokio::test]
async fn the_addressees_node_does_not_hand_on_a_message_that_looks_secret() {
    let (alice, app, bob, _) = two_teams().await;
    let message = MessageFromAgent {
        id: EnvelopeId::from_bytes([47; 16]),
        org: id("acme"),
        team: id("app"),
        to: "author".into(),
        from_team: id("web"),
        from: "reviewer".into(),
        text: SECRET.into(),
        in_reply_to: None,
        at: bob.node.now_text(),
    };
    let record = SentRecord {
        message: message.clone(),
        state: SentState::Queued,
        reason: None,
        told_at: None,
        tries: 0,
        agent_key: None,
    };
    bob.node
        .store()
        .save_agent_messages_sent(&id("acme"), &[record])
        .unwrap();

    let path = routes::agent_notice(&id("acme"), &id("app"), &id("web"), &message.id);
    let auth = sign_request_for_peer(&bob.node, &id("acme"), &alice.url(), "POST", &path).unwrap();
    let mut request = reqwest::Client::new().post(format!("{}{path}", alice.url()));
    for (name, value) in agency_adapters::peers::read_headers(&auth) {
        request = request.header(name, value);
    }
    let (status, said) = body(request.send().await.unwrap()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .contains("looked as if it held a secret"),
        "{said}"
    );
    assert!(app.lock().unwrap().agent_messages.is_empty());
}
