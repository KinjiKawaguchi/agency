//! Which part of the way to an agent is silent, and since when, as the home node tells it of a message and of a decision
//! that wait (docs/protocol.md, "Which part of the way is silent").
mod common;

use agency_core::conversations::{read_runtime, read_team_node, store, ConversationRecord};
use agency_core::outbox::deliver_due;
use agency_core::views::{refresh, Replica};
use agency_proto::clock::{self, Duration};
use agency_proto::reason::ReasonCode;
use agency_proto::{AccountKey, Envelope, EnvelopeId, EnvelopeKind, Kind, Signed};
use common::guests::{call, with_guest, CAROL};
use common::talk::{delivered, ready, remote, send, written};
use common::{
    answer, device, get, id, joined_bob, post, sign_answer_as, Running, ENVELOPES, TOKEN,
};
use reqwest::{Method, StatusCode};
use serde_json::{json, Value};

const WEB: &str = "/api/orgs/acme/teams/web";
const APP: &str = "/api/orgs/acme/teams/app";

async fn read(running: &Running, path: &str) -> Value {
    let (status, answer) = common::body(get(running, path).send().await.unwrap()).await;
    assert_eq!(status, StatusCode::OK, "{path}: {answer}");
    answer
}

/// The account's one message to the team's `lead`, as its client reads it.
async fn message(running: &Running, team: &str) -> Value {
    read(running, &format!("{team}/conversations/lead")).await["entries"][0].clone()
}

async fn sent(alice: &Running, phone: &AccountKey, path: &str, team: &str) -> EnvelopeId {
    let signed = written(alice, phone, team, "Where are we?");
    let (status, answer) = send(alice, &format!("{path}/messages"), &signed).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{answer}");
    signed.body.id
}

/// The clocks of both nodes moved on: a node takes no request signed much later than its own time.
fn later(nodes: [&Running; 2], seconds: i64) {
    for node in nodes {
        node.clock.advance(Duration::seconds(seconds));
    }
}

/// The next read `nodes[0]` makes of the team on `nodes[1]`, past the wait after a failed one. Gives its time.
async fn read_again(nodes: [&Running; 2]) -> String {
    later(nodes, 300);
    refresh(&nodes[0].node).await.unwrap();
    nodes[0].node.now_text()
}

#[tokio::test]
async fn a_message_to_a_team_elsewhere_names_the_part_that_is_silent_at_each_step() {
    let (alice, mut bob, memory, phone) = remote().await;
    read_again([&alice, &bob]).await;
    let id_of_it = sent(&alice, &phone, WEB, "web").await;
    let on_its_way = message(&alice, WEB).await;
    assert_eq!(on_its_way["state"], "queued");
    assert!(on_its_way.get("waitsOn").is_none(), "{on_its_way}");

    later([&alice, &bob], 5);
    deliver_due(&alice.node).await.unwrap();
    let handed = alice.node.now_text();
    later([&alice, &bob], 60);
    let taken = message(&alice, WEB).await;
    assert_eq!(
        taken["waitsOn"],
        json!({ "part": "agent", "since": handed }),
        "{taken}"
    );

    bob.stop().await;
    let silent_since = read_again([&alice, &bob]).await;
    read_again([&alice, &bob]).await;
    let silent = message(&alice, WEB).await;
    assert_eq!(
        silent["waitsOn"],
        json!({ "part": "teamNode", "since": silent_since }),
        "{silent}"
    );

    bob.start().await;
    read_again([&alice, &bob]).await;
    let back = message(&alice, WEB).await;
    assert_eq!(
        back["waitsOn"],
        json!({ "part": "agent", "since": handed }),
        "{back}"
    );

    memory.lock().unwrap().conversation = vec![delivered(&alice, &id_of_it)];
    read_runtime(&bob.node, &id("acme"), &id("web"), 0)
        .await
        .unwrap();
    read_team_node(&alice.node, &id("acme"), &id("web"))
        .await
        .unwrap();
    let arrived = message(&alice, WEB).await;
    assert_eq!(arrived["state"], "delivered");
    assert!(arrived.get("waitsOn").is_none(), "{arrived}");
}

#[tokio::test]
async fn a_message_that_never_reached_the_teams_node_waits_for_that_node() {
    let (alice, mut bob, _memory, phone) = remote().await;
    read_again([&alice, &bob]).await;
    bob.stop().await;
    sent(&alice, &phone, WEB, "web").await;
    deliver_due(&alice.node).await.unwrap();
    let silent_since = read_again([&alice, &bob]).await;
    assert_eq!(
        message(&alice, WEB).await["waitsOn"],
        json!({ "part": "teamNode", "since": silent_since })
    );
}

#[tokio::test]
async fn a_message_kept_before_the_time_was_written_down_says_nothing() {
    let (alice, bob, _memory, phone) = remote().await;
    read_again([&alice, &bob]).await;
    sent(&alice, &phone, WEB, "web").await;
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(message(&alice, WEB).await["waitsOn"]["part"], "agent");
    let (org, team) = (id("acme"), id("web"));
    let older = alice.node.store().conversation(&org, &team).unwrap();
    let older = older
        .into_iter()
        .map(|record| ConversationRecord {
            handed_at: None,
            ..record
        })
        .collect();
    store(&alice.node, &org, &team, older).unwrap();
    let told = message(&alice, WEB).await;
    assert_eq!(told["state"], "queued");
    assert!(told.get("waitsOn").is_none(), "{told}");
}

#[tokio::test]
async fn a_message_to_a_team_here_waits_for_the_agent_since_the_team_took_it() {
    let (alice, _memory, phone) = ready().await;
    sent(&alice, &phone, APP, "app").await;
    deliver_due(&alice.node).await.unwrap();
    let taken = alice.node.now_text();
    alice.clock.advance(Duration::seconds(60));
    assert_eq!(
        message(&alice, APP).await["waitsOn"],
        json!({ "part": "agent", "since": taken })
    );
}

/// Bob's or alice's answer to `r-1` of alice's team `app`, kept by their own node.
async fn decided(running: &Running, key: &AccountKey) {
    let envelope = EnvelopeId::from_bytes([7; 16]);
    let signed = sign_answer_as(running, key, "r-1", answer("a"), envelope);
    let request = post(running, ENVELOPES, &json!({ "envelope": signed }));
    let response = request.header("x-agency-token", TOKEN).send().await;
    let (status, answer) = common::body(response.unwrap()).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{answer}");
}

/// The state of the one decision the log holds, which reading it alone gives too.
async fn decision(running: &Running) -> Value {
    let entry = read(running, "/api/decisions").await["entries"][0].clone();
    let alone = read(
        running,
        &format!("/api/decisions/{}", entry["id"].as_str().unwrap()),
    )
    .await;
    assert_eq!(entry["state"], alone["state"]);
    entry["state"].clone()
}

#[tokio::test]
async fn a_decision_for_a_team_elsewhere_names_the_teams_node_once_a_read_of_it_got_no_answer() {
    let (mut alice, memory) = common::alice().await;
    let bob = joined_bob(&alice).await;
    common::for_bob(&alice, &memory, "r-1");
    let key = device(&bob).await;
    read_again([&bob, &alice]).await;
    alice.stop().await;
    decided(&bob, &key).await;
    deliver_due(&bob.node).await.unwrap();
    let queued = decision(&bob).await;
    assert_eq!(
        (queued["kind"].as_str(), queued["attempts"].as_u64()),
        (Some("queued"), Some(1))
    );
    assert!(
        queued.get("waitsOn").is_none(),
        "its last read was answered: {queued}"
    );

    let silent_since = read_again([&bob, &alice]).await;
    read_again([&bob, &alice]).await;
    assert_eq!(
        decision(&bob).await["waitsOn"],
        json!({ "part": "teamNode", "since": silent_since })
    );

    alice.start().await;
    deliver_due(&bob.node).await.unwrap();
    assert_eq!(decision(&bob).await, json!({ "kind": "delivered" }));
}

#[tokio::test]
async fn a_decision_for_a_team_here_waits_for_the_agent_once_the_runtime_did_not_take_it() {
    let (alice, memory) = common::alice().await;
    let key = device(&alice).await;
    memory.lock().unwrap().views_fail = true;
    decided(&alice, &key).await;
    let kept = alice.node.now_text();
    assert!(
        decision(&alice).await.get("waitsOn").is_none(),
        "not tried yet"
    );

    alice.clock.advance(Duration::seconds(5));
    deliver_due(&alice.node).await.unwrap();
    let tried = decision(&alice).await;
    assert_eq!(
        tried["waitsOn"],
        json!({ "part": "agent", "since": kept }),
        "{tried}"
    );
}

/// A guest's decision waits while its team goes to another node, which has been silent since before the decision.
#[tokio::test]
async fn a_guest_is_not_told_that_a_node_was_silent_before_they_decided() {
    let (alice, laptop) = with_guest().await;
    let envelope = Envelope {
        id: EnvelopeId::from_bytes([0x82; 16]),
        org: id("acme"),
        team: id("app"),
        kind: EnvelopeKind::Answer,
        target: "r-2".into(),
        payload: answer("ok"),
        account: id("carol"),
        at: alice.node.now_text(),
    };
    let signer = laptop.public().device_id();
    let signed = Signed::sign(Kind::Envelope, envelope, signer, &laptop).unwrap();
    let body = Some(json!({ "envelope": signed }));
    let (status, kept) = call(&alice, Method::POST, ENVELOPES, CAROL, body).await;
    assert_eq!(status, 202, "{kept}");

    let silent_since = clock::format(alice.node.now() - Duration::hours(2));
    let silent = Replica {
        tried_at: alice.node.now_text(),
        error_code: Some(ReasonCode::CouldNotReach),
        failures: 3,
        failing_since: Some(silent_since),
        ..Replica::default()
    };
    alice
        .node
        .update_config(|config| config.teams.clear())
        .unwrap();
    let store = alice.node.store();
    store
        .save_replica(&id("acme"), &id("app"), &silent)
        .unwrap();

    let (_, log) = call(&alice, Method::GET, "/api/decisions", CAROL, None).await;
    let entry = &log["entries"][0];
    assert_eq!(
        entry["state"]["waitsOn"],
        json!({ "part": "teamNode", "since": entry["decidedAt"] }),
        "{log}"
    );
}

/// A client whose first request got no answer sends the same message again, and the team's node says it has it.
#[tokio::test]
async fn a_message_that_is_sent_again_keeps_the_time_it_was_first_taken() {
    let (alice, bob, _memory, phone) = remote().await;
    read_again([&alice, &bob]).await;
    let signed = written(&alice, &phone, "web", "Where are we?");
    let mut times = vec![];
    for _ in 0..2 {
        let (status, kept) = send(&alice, &format!("{WEB}/messages"), &signed).await;
        assert_eq!(status, StatusCode::ACCEPTED, "{kept}");
        deliver_due(&alice.node).await.unwrap();
        assert!(alice.node.store().pending_parcels().unwrap().is_empty());
        times.push(message(&alice, WEB).await["waitsOn"].clone());
        later([&alice, &bob], 60);
    }
    assert_eq!(times[0]["part"], "agent");
    assert_eq!(times[0], times[1]);
}
