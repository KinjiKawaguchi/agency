//! Which part of the way to an agent is silent, and since when, as the home node tells it of a message and of a decision
//! that wait (docs/protocol.md, "Which part of the way is silent").
mod common;

use agency_core::conversations::{read_runtime, read_team_node, store, ConversationRecord};
use agency_core::outbox::{deliver_due, Parcel};
use agency_core::views::{refresh, LastRead, Replica};
use agency_proto::clock::{self, Duration};
use agency_proto::org::TeamPlace;
use agency_proto::{AccountKey, Envelope, EnvelopeId, EnvelopeKind, Kind, Signed};
use common::guests::{call, with_guest, CAROL};
use common::talk::{delivered, ready, remote, send, written};
use common::{
    answer, device, get, id, joined_bob, post, sign_answer_as, Running, ENVELOPES, TOKEN,
};
use reqwest::{Method, StatusCode};
use serde_json::{json, Value};
use std::collections::BTreeMap;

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
            handed: None,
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

/// The parcel does not say whether the runtime or this node itself failed.
#[tokio::test]
async fn of_a_decision_for_a_team_here_nothing_is_said() {
    let (alice, memory) = common::alice().await;
    let key = device(&alice).await;
    memory.lock().unwrap().views_fail = true;
    decided(&alice, &key).await;
    deliver_due(&alice.node).await.unwrap();
    let tried = decision(&alice).await;
    assert_eq!(tried["attempts"], 1, "{tried}");
    assert!(tried.get("waitsOn").is_none(), "{tried}");
}

/// Carol's answer, signed as made at `at`, kept by alice's node, whose team then goes to a node that gives no answer.
async fn guests_decision(at: impl Fn(&Running) -> String) -> Running {
    let (alice, laptop) = with_guest().await;
    let envelope = Envelope {
        id: EnvelopeId::from_bytes([0x82; 16]),
        org: id("acme"),
        team: id("app"),
        kind: EnvelopeKind::Answer,
        target: "r-2".into(),
        payload: answer("ok"),
        account: id("carol"),
        at: at(&alice),
    };
    let signer = laptop.public().device_id();
    let signed = Signed::sign(Kind::Envelope, envelope, signer, &laptop).unwrap();
    let body = Some(json!({ "envelope": signed }));
    let (status, kept) = call(&alice, Method::POST, ENVELOPES, CAROL, body).await;
    assert_eq!(status, 202, "{kept}");
    alice
        .node
        .update_config(|config| config.teams.clear())
        .unwrap();
    alice
}

/// This node's reads of the team get no answer since `since`, the last one now.
fn silent_since(alice: &Running, since: Duration) {
    let (org, team) = (id("acme"), id("app"));
    let doc = alice.node.store().load_org(&org).unwrap().unwrap();
    let silent = Replica {
        tried_at: alice.node.now_text(),
        failures: 3,
        last_read: Some(LastRead {
            node: doc.body.team(&team).unwrap().node.clone(),
            silent_since: Some(clock::format(alice.node.now() - since)),
        }),
        ..Replica::default()
    };
    let store = alice.node.store();
    store.save_replica(&org, &team, &silent).unwrap();
}

/// The decision's parcel after a try that got no answer.
fn tried(alice: &Running) {
    let store = alice.node.store();
    let parcel = store.pending_parcels().unwrap().remove(0);
    let attempts = parcel.attempts + 1;
    store.put_parcel(&Parcel { attempts, ..parcel }).unwrap();
}

async fn told_to_carol(alice: &Running) -> Value {
    let (_, log) = call(alice, Method::GET, "/api/decisions", CAROL, None).await;
    assert_eq!(log["entries"][0]["state"]["kind"], "queued", "{log}");
    log["entries"][0]["state"]["waitsOn"].clone()
}

#[tokio::test]
async fn a_guest_is_told_only_since_when_their_decision_waits() {
    let alice = guests_decision(|alice| alice.node.now_text()).await;
    let queued = alice.node.now_text();
    alice.clock.advance(Duration::seconds(600));
    for silence in [Duration::hours(2), Duration::seconds(60)] {
        silent_since(&alice, silence);
        tried(&alice);
        assert_eq!(
            told_to_carol(&alice).await,
            json!({ "part": "teamNode", "since": queued }),
            "silent for {silence}"
        );
    }
}

#[tokio::test]
async fn a_guest_is_not_told_their_own_earlier_time_for_when_the_decision_waits() {
    let long_ago = |alice: &Running| clock::format(alice.node.now() - Duration::minutes(4));
    let alice = guests_decision(long_ago).await;
    let queued = alice.node.now_text();
    alice.clock.advance(Duration::seconds(600));
    silent_since(&alice, Duration::hours(2));
    tried(&alice);
    assert_eq!(told_to_carol(&alice).await["since"], queued);
}

#[tokio::test]
async fn a_guest_is_told_nothing_of_a_decision_that_was_not_tried() {
    let alice = guests_decision(|alice| alice.node.now_text()).await;
    alice.clock.advance(Duration::seconds(600));
    silent_since(&alice, Duration::hours(2));
    assert_eq!(told_to_carol(&alice).await, Value::Null);
}

#[tokio::test]
async fn an_error_is_no_silence_and_a_silence_after_it_has_its_own_beginning() {
    let (alice, mut bob, memory, phone) = remote().await;
    read_again([&alice, &bob]).await;
    sent(&alice, &phone, WEB, "web").await;
    memory.lock().unwrap().views_fail = true;
    read_again([&alice, &bob]).await;
    let refused = message(&alice, WEB).await;
    assert!(refused.get("waitsOn").is_none(), "{refused}");

    bob.stop().await;
    let silent_since = read_again([&alice, &bob]).await;
    read_again([&alice, &bob]).await;
    assert_eq!(
        message(&alice, WEB).await["waitsOn"],
        json!({ "part": "teamNode", "since": silent_since })
    );
}

/// Bob's node, silent at alice's last read while her message waits, and back since.
async fn back_after_a_silence() -> (Running, Running) {
    let (alice, mut bob, _memory, phone) = remote().await;
    let ghost = TeamPlace::new(id("ghost"), "Ghost", bob.url());
    agency_core::orgs::add_team(&alice.node, &id("acme"), ghost).unwrap();
    deliver_due(&alice.node).await.unwrap();
    read_again([&alice, &bob]).await;
    sent(&alice, &phone, WEB, "web").await;
    bob.stop().await;
    read_again([&alice, &bob]).await;
    assert_eq!(message(&alice, WEB).await["waitsOn"]["part"], "teamNode");
    bob.start().await;
    later([&alice, &bob], 5);
    (alice, bob)
}

async fn says_nothing(alice: &Running) {
    let told = message(alice, WEB).await;
    assert_eq!(told["state"], "queued");
    assert!(told.get("waitsOn").is_none(), "{told}");
}

#[tokio::test]
async fn a_node_that_takes_the_message_after_the_failed_read_is_not_called_silent() {
    let (alice, _bob) = back_after_a_silence().await;
    deliver_due(&alice.node).await.unwrap();
    assert!(alice.node.store().pending_parcels().unwrap().is_empty());
    says_nothing(&alice).await;
}

/// Bob's node cannot keep the message now and says so: it is tried again, and the node is there.
#[tokio::test]
async fn a_node_that_answers_the_message_with_an_error_is_not_called_silent() {
    let (alice, bob) = back_after_a_silence().await;
    let folder = bob.data_dir().join("conversations/acme");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("web.json"), "{").unwrap();
    deliver_due(&alice.node).await.unwrap();
    let parcels = alice.node.store().pending_parcels().unwrap();
    let failure = parcels[0].last_error.as_ref().unwrap();
    assert!(
        failure.ends_with("(503)") || failure.ends_with("(500)"),
        "{failure}"
    );
    says_nothing(&alice).await;
}

/// The team's conversations come from the same node.
#[tokio::test]
async fn a_node_that_answers_another_read_is_not_called_silent() {
    let (alice, _bob) = back_after_a_silence().await;
    read_team_node(&alice.node, &id("acme"), &id("web"))
        .await
        .unwrap();
    says_nothing(&alice).await;
}

#[tokio::test]
async fn a_node_that_answers_the_read_of_another_team_is_not_called_silent() {
    let (alice, _bob) = back_after_a_silence().await;
    let (org, ghost) = (id("acme"), id("ghost"));
    let store = alice.node.store();
    store.delete_replica(&org, &ghost).unwrap();
    refresh(&alice.node).await.unwrap();
    let read = store.load_replica(&org, &ghost).unwrap().unwrap();
    assert!(read.is_not_found, "{read:?}");
    says_nothing(&alice).await;
}

#[tokio::test]
async fn a_node_that_says_what_it_is_is_not_called_silent() {
    let (alice, _bob) = back_after_a_silence().await;
    let store = alice.node.store();
    store
        .save_peer_abouts(&id("acme"), &BTreeMap::new())
        .unwrap();
    let doc = store.load_org(&id("acme")).unwrap().unwrap();
    agency_core::peer_about::refresh(&alice.node, &doc.body)
        .await
        .unwrap();
    says_nothing(&alice).await;
}

/// A message that was first taken by the node where the team was before, and is sent again.
#[tokio::test]
async fn a_message_that_another_node_takes_after_a_move_has_the_time_of_that_node() {
    let (alice, bob, _memory, phone) = remote().await;
    read_again([&alice, &bob]).await;
    let signed = written(&alice, &phone, "web", "Where are we?");
    let path = format!("{WEB}/messages");
    send(&alice, &path, &signed).await;
    deliver_due(&alice.node).await.unwrap();
    let (org, team) = (id("acme"), id("web"));
    let mut kept = alice.node.store().conversation(&org, &team).unwrap();
    kept[0].handed.as_mut().unwrap().node = "https://before.example".into();
    store(&alice.node, &org, &team, kept).unwrap();
    says_nothing(&alice).await;

    later([&alice, &bob], 60);
    send(&alice, &path, &signed).await;
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(
        message(&alice, WEB).await["waitsOn"],
        json!({ "part": "agent", "since": alice.node.now_text() })
    );
}

/// The org places the team on another node: what the node before it took, or did not answer, says nothing of that one.
#[tokio::test]
async fn nothing_of_the_node_before_a_move_is_said_of_the_new_one() {
    let (alice, mut bob, _memory, phone) = remote().await;
    read_again([&alice, &bob]).await;
    sent(&alice, &phone, WEB, "web").await;
    deliver_due(&alice.node).await.unwrap();
    let (org, team) = (id("acme"), id("web"));
    let store = alice.node.store();
    let record = store.conversation(&org, &team).unwrap().remove(0);
    let handed = record.handed.unwrap();
    assert_eq!(handed.node, bob.url());

    bob.stop().await;
    read_again([&alice, &bob]).await;
    let replica = store.load_replica(&org, &team).unwrap().unwrap();
    let last_read = replica.last_read.clone().unwrap();
    assert_eq!(last_read.node, bob.url());
    assert_eq!(message(&alice, WEB).await["waitsOn"]["part"], "teamNode");

    let moved = Replica {
        last_read: Some(LastRead {
            node: "https://before.example".into(),
            ..last_read
        }),
        ..replica
    };
    store.save_replica(&org, &team, &moved).unwrap();
    let told = message(&alice, WEB).await;
    assert!(told.get("waitsOn").is_none(), "{told}");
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

#[tokio::test]
async fn a_hand_over_that_cannot_be_written_down_is_in_the_journal_without_the_messages_words() {
    let (alice, bob, _memory, phone) = remote().await;
    read_again([&alice, &bob]).await;
    sent(&alice, &phone, WEB, "web").await;
    let kept = alice.data_dir().join("conversations/acme/web.json");
    std::fs::write(kept, "{").unwrap();
    deliver_due(&alice.node).await.unwrap();
    assert!(alice.node.store().pending_parcels().unwrap().is_empty());
    let journal = std::fs::read_to_string(alice.data_dir().join("logs/node.jsonl")).unwrap();
    let line = "when the node of acme/web took a message could not be written down";
    assert!(journal.contains(line), "{journal}");
    assert!(!journal.contains("Where are we?"), "{journal}");
}
