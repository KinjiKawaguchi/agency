//! Which part of the way to an agent is silent, and since when, as the home node tells it of a message and of a decision
//! that wait (docs/protocol.md, "Which part of the way is silent").
mod common;

use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::conversations::{read_runtime, read_team_node, store, ConversationRecord};
use agency_core::node::Node;
use agency_core::outbox::{deliver_due, Parcel, ParcelBody};
use agency_core::views::refresh;
use agency_proto::clock::{self, Duration};
use agency_proto::org::TeamPlace;
use agency_proto::{AccountKey, Envelope, EnvelopeId, EnvelopeKind, Kind, Signed};
use common::guests::{call, with_guest, CAROL};
use common::talk::{delivered, knows_as_of_this_release, ready, remote, send, written};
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

/// Two passes that get no answer, one after the other. Gives the time of the first.
async fn read_twice(nodes: [&Running; 2]) -> String {
    let first = read_again(nodes).await;
    read_again(nodes).await;
    first
}

fn says_nothing(message: &Value) {
    assert_eq!(message["state"], "queued", "{message}");
    assert!(message.get("waitsOn").is_none(), "{message}");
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
    says_nothing(&message(&alice, WEB).await);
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
    later([&alice, &bob], 5);
    sent(&alice, &phone, WEB, "web").await;
    deliver_due(&alice.node).await.unwrap();
    let silent_since = alice.node.now_text();
    read_twice([&alice, &bob]).await;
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
    later([&bob, &alice], 5);
    decided(&bob, &key).await;
    deliver_due(&bob.node).await.unwrap();
    let queued = decision(&bob).await;
    assert_eq!(
        (queued["kind"].as_str(), queued["attempts"].as_u64()),
        (Some("queued"), Some(1))
    );
    assert!(
        queued.get("waitsOn").is_none(),
        "one try is a pause: {queued}"
    );

    let silent_since = bob.node.now_text();
    read_twice([&bob, &alice]).await;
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

/// Where no node listens.
const GONE: &str = "http://127.0.0.1:1";

/// Carol's answer, signed as made at `at` and kept by alice's node; the team then goes to a node that gave no answer
/// before the decision (`is_gone_before`) or gives none since. Gives when her decision was queued.
async fn guests_decision(
    is_gone_before: bool,
    at: impl Fn(&Running) -> String,
) -> (Running, String) {
    let (alice, laptop) = with_guest().await;
    knows_as_of_this_release(&alice, GONE);
    let passes = || async {
        for _ in 0..2 {
            alice.clock.advance(Duration::seconds(30));
            refresh(&alice.node).await.unwrap();
        }
    };
    if is_gone_before {
        let ghost = TeamPlace::new(id("ghost"), "Ghost", GONE);
        agency_core::orgs::add_team(&alice.node, &id("acme"), ghost).unwrap();
        passes().await;
    }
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
    let queued = alice.node.now_text();

    agency_core::orgs::move_team(&alice.node, &id("acme"), &id("app"), GONE.into()).unwrap();
    alice
        .node
        .update_config(|config| config.teams.clear())
        .unwrap();
    passes().await;
    (alice, queued)
}

/// The decision's parcel after a try that got no answer.
fn tried(alice: &Running) {
    let store = alice.node.store();
    let parcels = store.pending_parcels().unwrap();
    let is_hers = |parcel: &Parcel| matches!(parcel.body, ParcelBody::Envelope(_));
    let parcel = parcels.into_iter().find(is_hers).unwrap();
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
    for is_gone_before in [true, false] {
        let (alice, queued) = guests_decision(is_gone_before, |alice| alice.node.now_text()).await;
        assert_eq!(told_to_carol(&alice).await, Value::Null, "not tried yet");
        tried(&alice);
        assert_eq!(
            told_to_carol(&alice).await,
            json!({ "part": "teamNode", "since": queued }),
            "silent before the decision: {is_gone_before}"
        );
    }
}

#[tokio::test]
async fn a_guest_is_not_told_their_own_earlier_time_for_when_the_decision_waits() {
    let long_ago = |alice: &Running| clock::format(alice.node.now() - Duration::minutes(4));
    let (alice, queued) = guests_decision(true, long_ago).await;
    tried(&alice);
    assert_eq!(told_to_carol(&alice).await["since"], queued);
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

/// Bob's node in front of whose team reads a runtime hangs: no such read gets an answer, and everything else does. The
/// reader's 8 seconds are not waited out: the connection is closed at once, which it takes for no answer alike.
async fn serve_with_a_hung_runtime(bob: &mut Running) -> tokio::task::JoinHandle<()> {
    async fn hang(
        request: axum::extract::Request,
        next: axum::middleware::Next,
    ) -> axum::response::Response {
        let is_a_team_read = request.uri().path().contains("/teams/");
        assert!(!is_a_team_read, "the runtime hangs");
        next.run(request).await
    }
    bob.stop().await;
    let app = bob.app().layer(axum::middleware::from_fn(hang));
    let listener = bob.stand_in();
    let service = app.into_make_service_with_connect_info::<std::net::SocketAddr>();
    tokio::spawn(async move { axum::serve(listener, service).await.unwrap() })
}

#[tokio::test]
async fn a_node_whose_runtime_hangs_is_never_called_silent() {
    let (alice, mut bob, _memory, phone) = remote().await;
    read_again([&alice, &bob]).await;
    sent(&alice, &phone, WEB, "web").await;
    let server = serve_with_a_hung_runtime(&mut bob).await;
    for _ in 0..4 {
        read_again([&alice, &bob]).await;
        let store = alice.node.store();
        let replica = store.load_replica(&id("acme"), &id("web")).unwrap();
        let code = replica.unwrap().error_code;
        assert_eq!(code, Some(agency_proto::reason::ReasonCode::CouldNotReach));
        says_nothing(&message(&alice, WEB).await);
    }
    server.abort();
}

#[tokio::test]
async fn an_answer_between_two_silences_ends_the_first() {
    let (alice, mut bob, _memory, phone) = remote().await;
    read_again([&alice, &bob]).await;
    sent(&alice, &phone, WEB, "web").await;
    bob.stop().await;
    read_twice([&alice, &bob]).await;
    assert_eq!(message(&alice, WEB).await["waitsOn"]["part"], "teamNode");

    // The message is taken, and no read of the team is made before the node falls silent again.
    bob.start().await;
    later([&alice, &bob], 5);
    deliver_due(&alice.node).await.unwrap();
    assert!(alice.node.store().pending_parcels().unwrap().is_empty());
    says_nothing(&message(&alice, WEB).await);

    bob.stop().await;
    let silent_since = read_twice([&alice, &bob]).await;
    assert_eq!(
        message(&alice, WEB).await["waitsOn"],
        json!({ "part": "teamNode", "since": silent_since })
    );
}

#[tokio::test]
async fn after_a_restart_a_silence_begins_with_the_first_try() {
    let (alice, mut bob, _memory, phone) = remote().await;
    read_again([&alice, &bob]).await;
    sent(&alice, &phone, WEB, "web").await;
    bob.stop().await;
    read_twice([&alice, &bob]).await;

    let reopened = agency_node::open(
        agency_adapters::files::DataDir::new(alice.data_dir()),
        agency_node::Overrides {
            runtime: Some(common::memory_runtime().0),
            clock: Some(std::sync::Arc::new(alice.clock.clone())),
            root_keys: Some(alice.root_keys.clone()),
            ..agency_node::Overrides::default()
        },
    )
    .unwrap();
    says_nothing(&kept_by(&reopened.node).await);
    later([&alice, &bob], 300);
    let silent_since = alice.node.now_text();
    for _ in 0..2 {
        refresh(&reopened.node).await.unwrap();
        later([&alice, &bob], 300);
    }
    assert_eq!(
        kept_by(&reopened.node).await["waitsOn"],
        json!({ "part": "teamNode", "since": silent_since })
    );
}

async fn kept_by(node: &Node) -> Value {
    let (org, team) = (id("acme"), id("web"));
    let read = agency_core::conversations::conversation(node, &org, &team, "lead");
    serde_json::to_value(read.await.unwrap()).unwrap()["entries"][0].clone()
}

/// The org places `web` on alice's own node, which runs it from now on.
fn web_moves_to(alice: &Running) {
    agency_core::orgs::move_team(&alice.node, &id("acme"), &id("web"), alice.url()).unwrap();
    let command = RuntimeCommand::of(vec!["/nonexistent".into()]);
    let web = HostedTeam::new(id("acme"), id("web"), id("alice"), command);
    let run = |config: &mut agency_core::config::NodeConfig| config.teams.push(web);
    alice.node.update_config(run).unwrap();
}

#[tokio::test]
async fn a_message_that_the_node_before_a_move_took_is_not_said_to_be_here() {
    let (alice, bob, _memory, phone) = remote().await;
    read_again([&alice, &bob]).await;
    sent(&alice, &phone, WEB, "web").await;
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(message(&alice, WEB).await["waitsOn"]["part"], "agent");
    web_moves_to(&alice);
    says_nothing(&message(&alice, WEB).await);
}

#[tokio::test]
async fn a_message_on_its_way_at_a_move_waits_for_the_agent_once_the_runtime_here_took_it() {
    let (alice, bob, _memory, phone) = remote().await;
    read_again([&alice, &bob]).await;
    sent(&alice, &phone, WEB, "web").await;
    web_moves_to(&alice);
    says_nothing(&message(&alice, WEB).await);

    later([&alice, &bob], 5);
    deliver_due(&alice.node).await.unwrap();
    assert!(alice.node.store().pending_parcels().unwrap().is_empty());
    assert_eq!(
        message(&alice, WEB).await["waitsOn"],
        json!({ "part": "agent", "since": alice.node.now_text() })
    );
}

/// A pass asks only some of the org's nodes for the definition: of the others only the reads that hang are left.
#[tokio::test]
async fn reads_that_may_wait_for_a_runtime_are_no_proof_of_a_silence() {
    let (alice, mut bob, _memory, phone) = remote().await;
    read_again([&alice, &bob]).await;
    sent(&alice, &phone, WEB, "web").await;
    let server = serve_with_a_hung_runtime(&mut bob).await;
    for _ in 0..3 {
        later([&alice, &bob], 30);
        let read = read_team_node(&alice.node, &id("acme"), &id("web")).await;
        assert!(read.is_err());
        says_nothing(&message(&alice, WEB).await);
    }
    server.abort();
}

/// A client sends the same message again after the org placed the team on another node.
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
    says_nothing(&message(&alice, WEB).await);

    later([&alice, &bob], 60);
    send(&alice, &path, &signed).await;
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(
        message(&alice, WEB).await["waitsOn"],
        json!({ "part": "agent", "since": alice.node.now_text() })
    );
}
