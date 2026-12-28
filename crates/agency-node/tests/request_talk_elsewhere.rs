//! The requests in talk of a team on another node: what the team's node gives of the team's turn, and to whom.
mod common;

use agency_adapters::memory::MemoryRuntimeState;
use agency_adapters::peers::read_headers;
use agency_core::decisions::Decided;
use agency_core::outbox::deliver_due;
use agency_core::peer_about::{read_origin, PeerAbout};
use agency_core::read_auth::{sign_for_peer, sign_read_for, ReadAuth};
use agency_core::views::refresh_now;
use agency_proto::about::About;
use agency_proto::{clock, AccountKey, Id};
use common::talk::{agent, ready};
use common::{body, decide_as, device, get, id, joined_bob, post, Running, TOKEN};
use reqwest::{Client, StatusCode};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

type Memory = Arc<Mutex<MemoryRuntimeState>>;

const APART: &str = "/api/orgs/acme/teams/app/view?talk=apart";
const TALK: &str = "/fed/v1/teams/acme/app/requests-in-talk";
const AGENT: &str = "/api/orgs/acme/teams/app/agents/backend";

async fn as_agent(running: &Running, op: &str, input: Value) -> Value {
    let call = post(running, &format!("{AGENT}/{op}"), &input).header("x-agency-token", TOKEN);
    let (status, answer) = body(call.send().await.unwrap()).await;
    assert_eq!(status, 200, "{answer}");
    answer
}

async fn read(running: &Running, path: &str) -> Value {
    let (status, snapshot) = body(get(running, path).send().await.unwrap()).await;
    assert_eq!(status, 200, "{snapshot}");
    snapshot
}

async fn seen(running: &Running, request: &str, up_to: &str) -> StatusCode {
    let path = format!("/api/orgs/acme/teams/app/requests/{request}/seen");
    let call = post(running, &path, &json!({ "upTo": up_to })).header("x-agency-token", TOKEN);
    body(call.send().await.unwrap()).await.0
}

/// What `bob` keeps of the records of what he has seen, by request.
fn kept(bob: &Running) -> Vec<String> {
    let path = bob.data_dir().join("request-seen.json");
    let record: Value = std::fs::read(path)
        .ok()
        .map_or_else(|| json!({}), |raw| serde_json::from_slice(&raw).unwrap());
    let of_team = record["teams"]["bob/acme/app"].as_object();
    of_team.map_or_else(Vec::new, |all| all.keys().cloned().collect())
}

struct Two {
    alice: Running,
    bob: Running,
    /// Bob's device, which signs what he writes.
    key: AccountKey,
}

/// alice's node runs acme/app, with bob, whose node is apart, as its reviewer. `a-1` is a proposal to him, and bob's
/// node has read the team.
async fn with_bobs_proposal() -> (Two, Memory) {
    let (alice, memory, _) = ready().await;
    memory.lock().unwrap().people = vec![agent("backend")];
    alice
        .node
        .update_config(|config| {
            config.teams[0].people.insert("reviewer".into(), id("bob"));
        })
        .unwrap();
    let bob = joined_bob(&alice).await;
    let key = device(&bob).await;
    let proposal = json!({
        "kind": "proposal",
        "title": "Make a key?",
        "context": "Why it matters.",
        "to": "reviewer",
        "options": [{ "key": "a", "text": "Make it", "isRecommended": true }, { "key": "b", "text": "Leave it" }],
    });
    assert_eq!(as_agent(&alice, "ask", proposal).await["id"], "a-1");
    read_origin(&bob.node, &id("acme"), &alice.url())
        .await
        .unwrap();
    refresh_now(&bob.node).await.unwrap();
    (Two { alice, bob, key }, memory)
}

async fn writes(two: &Two, choice: Option<&str>) {
    let payload = agency_proto::Payload {
        text: "Why this one?".into(),
        choice: choice.map(Into::into),
        seen: None,
    };
    let sent = decide_as(&two.bob, &two.key, "a-1", payload).await.unwrap();
    assert_eq!(sent, Decided::Delivered);
    deliver_due(&two.bob.node).await.unwrap();
    refresh_now(&two.bob.node).await.unwrap();
}

async fn replies(two: &Two) {
    let reply = json!({ "request": "a-1", "text": "Because." });
    as_agent(&two.alice, "reply", reply).await;
    refresh_now(&two.bob.node).await.unwrap();
}

#[tokio::test]
async fn a_request_of_a_team_elsewhere_is_in_talk_on_either_turn_and_keeps_what_was_seen() {
    let (two, _memory) = with_bobs_proposal().await;

    writes(&two, None).await;
    let asked = read(&two.bob, APART).await;
    replies(&two).await;
    let replied = read(&two.bob, APART).await;
    let at = replied["inTalk"]["a-1"]["repliedAt"].as_str();
    let at = at.unwrap_or_else(|| panic!("{replied}"));
    let marked = seen(&two.bob, "a-1", at).await;
    let after = read(&two.bob, APART).await;
    writes(&two, None).await;

    assert_eq!(
        asked["inTalk"]["a-1"],
        json!({ "isUnread": false }),
        "{asked}"
    );
    assert!(asked["view"]["requests"]
        .as_array()
        .unwrap()
        .iter()
        .any(|one| one["id"] == "a-1"));
    assert_eq!(
        asked["relayedFor"].get("a-1"),
        replied["relayedFor"].get("a-1")
    );
    assert_eq!(replied["inTalk"]["a-1"]["isUnread"], true);
    assert_eq!(replied["mine"], json!([]), "not in `mine` while in talk");
    assert_eq!(marked, 200);
    assert_eq!(after["inTalk"]["a-1"]["isUnread"], false);
    assert_eq!(kept(&two.bob), ["a-1"], "on the team's turn again");
}

#[tokio::test]
async fn a_closed_request_of_a_team_elsewhere_leaves_no_record() {
    let (two, _memory) = with_bobs_proposal().await;
    writes(&two, None).await;
    replies(&two).await;
    assert_eq!(seen(&two.bob, "a-1", "2030-01-01T00:00:00Z").await, 200);

    writes(&two, Some("a")).await;

    assert_eq!(read(&two.bob, APART).await.get("inTalk"), None);
    assert!(kept(&two.bob).is_empty());
}

/// What bob keeps of alice's node: a release without the capability of the read of the team's turn.
fn alice_gives_no_talk(two: &Two) {
    let mut about = About::of_release("0.3.0");
    about.capabilities.retain(|one| one != "peerRequestTalk");
    let read_at = clock::format(two.bob.node.now());
    let entry = PeerAbout {
        about: Some(about),
        read_at: Some(read_at.clone()),
        tried_at: read_at,
        ..PeerAbout::default()
    };
    two.bob
        .node
        .store()
        .save_peer_abouts(&id("acme"), &BTreeMap::from([(two.alice.url(), entry)]))
        .unwrap();
}

#[tokio::test]
async fn a_node_that_gives_no_talk_is_not_asked_and_drops_no_record() {
    let (two, _memory) = with_bobs_proposal().await;
    writes(&two, None).await;
    replies(&two).await;
    assert_eq!(seen(&two.bob, "a-1", "2030-01-01T00:00:00Z").await, 200);
    alice_gives_no_talk(&two);

    writes(&two, None).await;

    assert_eq!(read(&two.bob, APART).await.get("inTalk"), None);
    assert_eq!(kept(&two.bob), ["a-1"]);
}

/// A read of the team's talk by `account`, signed with `reader`'s key for `signed_path`, sent to alice's node.
/// What alice's node answers on the route of the requests in talk to a read signed as `auth`.
async fn federated(two: &Two, auth: &ReadAuth) -> (StatusCode, Value) {
    let mut request = Client::new().get(format!("{}{TALK}", two.alice.url()));
    for (name, value) in read_headers(auth) {
        request = request.header(name, value);
    }
    body(request.send().await.unwrap()).await
}

/// The read of `path` that bob's node makes of alice's.
fn of_alice(two: &Two, path: &str) -> ReadAuth {
    sign_for_peer(&two.bob.node, &id("acme"), &two.alice.url(), path).unwrap()
}

#[tokio::test]
async fn the_teams_node_gives_a_reader_their_own_requests_in_talk_alone() {
    let (two, memory) = with_bobs_proposal().await;
    let for_owner = json!({
        "kind": "proposal",
        "title": "Pay it now?",
        "context": "Why it matters.",
        "options": [{ "key": "a", "text": "Pay", "isRecommended": true }, { "key": "b", "text": "Wait" }],
    });
    assert_eq!(as_agent(&two.alice, "ask", for_owner).await["id"], "a-2");
    let phone = AccountKey::generate();
    writes(&two, None).await;
    assert_eq!(memory.lock().unwrap().asked.len(), 2);

    let (status, answer) = federated(&two, &of_alice(&two, TALK)).await;
    let another = federated(&two, &of_alice(&two, "/fed/v1/teams/acme/app/view")).await;
    let real = of_alice(&two, TALK);
    let audience = real
        .audience
        .as_deref()
        .expect("a read that names alice's node");
    let now = two.bob.node.now();
    let forged = sign_read_for(&phone, &id("bob"), "GET", TALK, now, audience);

    assert_eq!(status, 200, "{answer}");
    let ids: Vec<&str> = answer["requests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["a-1"]);
    assert_eq!(another.0, 404, "{another:?}");
    assert_eq!(federated(&two, &forged).await.0, 404);
}
