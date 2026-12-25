//! What an agent key leaves behind (agency#1167, step 2; docs/protocol.md, "Agent keys"): a request filed with a key
//! says so in the view (`via`), and says the key was revoked once it is; an agent message written with a key says so in
//! the copy for the root; and one still queued when its key is revoked is refused and never told again.
mod common;

use agency_adapters::files::DataDir;
use agency_adapters::memory::AgentMessageGate;
use agency_core::agent_keys;
use agency_core::agent_messages::{
    copies_of, read_back, retell_due, SentRecord, SentState, KEY_GONE,
};
use agency_core::ports::AgentKeyStore;
use agency_core::read_auth::sign_request_for_peer;
use agency_core::routes;
use agency_proto::agent_message::MessageFromAgent;
use agency_proto::clock::Duration;
use agency_proto::{EnvelopeId, TeamView};
use common::agent_keys::{call, grant_in, key};
use common::talk::{agent, two_teams, Memory};
use common::{alice, body, id, post, Running, TOKEN};
use reqwest::StatusCode;
use serde_json::{json, Value};

const BACKEND: &str = "/fed/v1/teams/acme/app/agents/backend";

async fn team() -> (Running, Memory) {
    let (alice, memory) = alice().await;
    memory.lock().unwrap().people = vec![agent("backend")];
    (alice, memory)
}

fn question(title: &str) -> Value {
    json!({ "kind": "question", "title": title, "context": "Why it matters." })
}

/// Each request of acme/app's view as the Client API serves it, by id, with its `via`.
async fn vias(alice: &Running) -> Vec<(String, Value)> {
    let url = format!("{}/api/orgs/acme/teams/app/view", alice.url());
    let view: Value = reqwest::get(url).await.unwrap().json().await.unwrap();
    view["view"]["requests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|request| {
            (
                request["id"].as_str().unwrap().to_owned(),
                request["via"].clone(),
            )
        })
        .collect()
}

fn via_of(vias: &[(String, Value)], id: &str) -> Value {
    vias.iter()
        .find(|(one, _)| one == id)
        .map(|(_, via)| via.clone())
        .unwrap_or_else(|| panic!("no request {id} in {vias:?}"))
}

fn revoke(running: &Running, seed: u8) {
    let revoked = agent_keys::revoke_grant(
        &DataDir::new(running.data_dir()),
        &key(seed).public().fingerprint(),
        running.node.now(),
    )
    .unwrap();
    assert!(revoked.unmarked.is_none(), "{:?}", revoked.unmarked);
}

#[tokio::test]
async fn a_request_filed_with_a_key_says_so_and_says_when_the_key_was_revoked() {
    let (alice, memory) = team().await;
    grant_in(&alice, "app", 1, "backend");
    grant_in(&alice, "app", 2, "backend");
    let (status, other) = call(
        &alice,
        2,
        "POST",
        &format!("{BACKEND}/ask"),
        &question("May I test?"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{other}");
    let other = other["id"].as_str().unwrap().to_owned();
    let (status, keyed) = call(
        &alice,
        1,
        "POST",
        &format!("{BACKEND}/ask"),
        &question("May I merge?"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{keyed}");
    let keyed = keyed["id"].as_str().unwrap().to_owned();
    let (status, local) = body(
        post(
            &alice,
            "/api/orgs/acme/teams/app/agents/backend/ask",
            &question("May I deploy?"),
        )
        .header("x-agency-token", TOKEN)
        .send()
        .await
        .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{local}");
    let local = local["id"].as_str().unwrap().to_owned();

    let seen = vias(&alice).await;
    assert_eq!(via_of(&seen, &keyed), "agent-key");
    assert_eq!(via_of(&seen, &local), Value::Null, "over loopback");

    // The runtime has no say: a `via` it gives is replaced by the node's own record.
    memory
        .lock()
        .unwrap()
        .asked
        .iter_mut()
        .for_each(|request| request.via = Some("agent-key".into()));
    assert_eq!(
        via_of(&vias(&alice).await, &local),
        Value::Null,
        "the runtime's word"
    );

    revoke(&alice, 1);
    let seen = vias(&alice).await;
    assert_eq!(via_of(&seen, &keyed), "revoked-agent-key");
    assert_eq!(via_of(&seen, &other), "agent-key", "another key's");
}

#[tokio::test]
async fn the_node_forgets_a_keyed_request_once_it_has_left_the_view() {
    let (alice, memory) = team().await;
    grant_in(&alice, "app", 1, "backend");
    let (status, first) = call(
        &alice,
        1,
        "POST",
        &format!("{BACKEND}/ask"),
        &question("First?"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{first}");
    // Closed and gone from the view, as far as the next ask can tell, which reads it a second later.
    memory.lock().unwrap().asked[0].id = "closed".into();
    alice.clock.advance(Duration::seconds(1));
    let (status, second) = call(
        &alice,
        1,
        "POST",
        &format!("{BACKEND}/ask"),
        &question("Second?"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{second}");

    assert_eq!(noted(&alice), [second["id"].as_str().unwrap()]);
}

/// Two keyed asks at once, through the tools: the first has read the view and waits in the runtime while the second
/// is filed and noted; then the first is filed and noted against the view it read, which does not have the second's.
/// Both keep their marks.
#[tokio::test]
async fn two_keyed_asks_at_once_both_keep_their_marks() {
    let (alice, memory) = team().await;
    grant_in(&alice, "app", 1, "backend");
    let gate = AgentMessageGate::default();
    memory.lock().unwrap().ask_gate = Some(gate.clone());
    let target = format!("{BACKEND}/ask");
    let asked_first = question("First?");
    let first = call(&alice, 1, "POST", &target, &asked_first);
    let second = async {
        gate.entered.notified().await;
        alice.clock.advance(Duration::seconds(1));
        let answer = call(&alice, 1, "POST", &target, &question("Second?")).await;
        // The runtime takes its time with the first: the view it was checked against is older than the second's mark.
        alice.clock.advance(Duration::seconds(1));
        gate.release.notify_one();
        answer
    };
    let ((status, first), (second_status, second)) = tokio::join!(first, second);
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(second_status, StatusCode::OK, "{second}");
    let (first, second) = (
        first["id"].as_str().unwrap(),
        second["id"].as_str().unwrap(),
    );

    assert_eq!(noted(&alice), [second, first]);
    let seen = vias(&alice).await;
    assert_eq!(via_of(&seen, first), "agent-key");
    assert_eq!(via_of(&seen, second), "agent-key");
}

/// The requests `agent-asks.json` holds, in its order.
fn noted(running: &Running) -> Vec<String> {
    DataDir::new(running.data_dir())
        .agent_asks()
        .unwrap()
        .into_iter()
        .map(|ask| ask.request)
        .collect()
}

/// Two keyed asks at once: the first has read the view and waits for the runtime while the second files its request
/// and notes it; the first then notes its own against the view it read, which does not have the second's yet. The
/// second's entry, and so its mark, is kept.
#[tokio::test]
async fn a_keyed_request_filed_while_another_keyed_ask_waits_keeps_its_mark() {
    let (alice, _) = team().await;
    grant_in(&alice, "app", 1, "backend");
    let read_at = alice.node.now();
    let url = format!("{}/api/orgs/acme/teams/app/view", alice.url());
    let read: Value = reqwest::get(url).await.unwrap().json().await.unwrap();
    let open: TeamView = serde_json::from_value(read["view"].clone()).unwrap();
    alice.clock.advance(Duration::seconds(1));
    let (status, meanwhile) = call(
        &alice,
        1,
        "POST",
        &format!("{BACKEND}/ask"),
        &question("Filed meanwhile?"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{meanwhile}");
    let meanwhile = meanwhile["id"].as_str().unwrap().to_owned();

    let (acme, app) = (id("acme"), id("app"));
    let fingerprint = key(1).public().fingerprint();
    let filed = agent_keys::Filed {
        org: &acme,
        team: &app,
        participant: "backend",
        request: "late",
        fingerprint: &fingerprint,
        open: &open,
        read_at,
    };
    agent_keys::note_ask(&DataDir::new(alice.data_dir()), &filed, alice.node.now()).unwrap();
    assert_eq!(noted(&alice), [meanwhile.as_str(), "late"]);
    assert_eq!(via_of(&vias(&alice).await, &meanwhile), "agent-key");
}

const REVIEWER: &str = "/fed/v1/teams/acme/web/agents/reviewer";

#[tokio::test]
async fn an_agent_message_written_with_a_key_says_so_in_the_copy_for_the_root() {
    let (_alice, _, bob, _) = two_teams().await;
    grant_in(&bob, "web", 1, "reviewer");
    let written = json!({ "team": "app", "to": "author", "text": "Line 40 drops the error." });
    let (status, sent) = call(
        &bob,
        1,
        "POST",
        &format!("{REVIEWER}/agent-messages"),
        &written,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{sent}");
    assert_eq!(sent["state"], "taken");

    let copies = copies_of(&bob.node, &id("acme"), &id("web"))
        .unwrap()
        .copies;
    let copy = copies
        .iter()
        .find(|copy| copy.message.id.as_str() == sent["id"].as_str().unwrap())
        .unwrap();
    assert_eq!(copy.via.as_deref(), Some("agent-key"));
    let record = bob
        .node
        .store()
        .agent_messages_sent(&id("acme"))
        .unwrap()
        .into_iter()
        .find(|record| record.message.id == copy.message.id)
        .unwrap();
    assert_eq!(record.agent_key, Some(key(1).public().fingerprint()));
}

/// A message `reviewer` of web wrote with the key of `seed`, kept on bob's node as not taken yet and due to be told.
fn queued_on(bob: &Running, seed: u8, n: u8) -> MessageFromAgent {
    let message = MessageFromAgent {
        id: EnvelopeId::from_bytes([n; 16]),
        org: id("acme"),
        team: id("app"),
        to: "author".into(),
        from_team: id("web"),
        from: "reviewer".into(),
        text: "Line 40 drops the error.".into(),
        in_reply_to: None,
        at: bob.node.now_text(),
    };
    let record = SentRecord {
        message: message.clone(),
        state: SentState::Queued,
        reason: None,
        told_at: None,
        tries: 0,
        agent_key: Some(key(seed).public().fingerprint()),
    };
    let kept = bob.node.store().agent_messages_sent(&id("acme")).unwrap();
    bob.node
        .store()
        .save_agent_messages_sent(&id("acme"), &[kept, vec![record]].concat())
        .unwrap();
    message
}

fn state_of(bob: &Running, message: &MessageFromAgent) -> (SentState, Option<String>) {
    let record = bob
        .node
        .store()
        .agent_messages_sent(&id("acme"))
        .unwrap()
        .into_iter()
        .find(|record| record.message.id == message.id)
        .unwrap();
    (record.state, record.reason)
}

#[tokio::test]
async fn a_message_queued_with_a_key_is_never_told_or_given_back_once_the_key_is_revoked() {
    let (alice, _, bob, _) = two_teams().await;
    grant_in(&bob, "web", 1, "reviewer");
    grant_in(&bob, "web", 2, "reviewer");
    let revoked = queued_on(&bob, 1, 21);
    let held = queued_on(&bob, 2, 22);
    let read = |message: &MessageFromAgent| {
        let path = routes::agent_message(&id("acme"), &id("web"), &message.id);
        let auth =
            sign_request_for_peer(&alice.node, &id("acme"), &bob.url(), "GET", &path).unwrap();
        read_back(&bob.node, &id("acme"), &id("web"), &message.id, &auth)
    };
    assert_eq!(
        read(&revoked).unwrap(),
        revoked,
        "given back while its key holds"
    );

    revoke(&bob, 1);
    alice.clock.advance(Duration::milliseconds(1));
    bob.clock.advance(Duration::milliseconds(1));
    assert!(
        read(&revoked).is_err(),
        "not given back once its key is revoked"
    );

    let retold = retell_due(&bob.node).await.unwrap();
    assert_eq!(
        (retold.told, retold.taken, retold.refused),
        (1, 1, 1),
        "{retold:?}"
    );
    assert_eq!(
        state_of(&bob, &revoked),
        (SentState::Refused, Some(KEY_GONE.into()))
    );
    assert_eq!(
        state_of(&bob, &held).0,
        SentState::Taken,
        "a key that holds"
    );
}

#[tokio::test]
async fn while_the_grants_cannot_be_read_a_message_queued_with_a_key_waits() {
    let (alice, _, bob, _) = two_teams().await;
    grant_in(&bob, "web", 1, "reviewer");
    let waiting = queued_on(&bob, 1, 23);
    std::fs::write(bob.data_dir().join("agent-keys.json"), "not json").unwrap();
    bob.clock.advance(Duration::milliseconds(1));
    let path = routes::agent_message(&id("acme"), &id("web"), &waiting.id);
    let auth = sign_request_for_peer(&alice.node, &id("acme"), &bob.url(), "GET", &path).unwrap();
    assert!(read_back(&bob.node, &id("acme"), &id("web"), &waiting.id, &auth).is_err());

    let retold = retell_due(&bob.node).await.unwrap();
    assert_eq!(
        (retold.told, retold.refused, retold.waiting),
        (0, 0, 1),
        "{retold:?}"
    );
    assert_eq!(state_of(&bob, &waiting).0, SentState::Queued);
}
