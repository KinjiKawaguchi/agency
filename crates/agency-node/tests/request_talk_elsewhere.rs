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
use agency_proto::clock::Duration;
use agency_proto::view::RequestTurn;
use agency_proto::{clock, AccountKey};
use common::talk::{agent, ready};
use common::{body, decide_as, get, hardware_device_with, id, joined_bob, post, Running, TOKEN};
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

/// What `bob`'s journal says of the reads of the talk.
fn said(bob: &Running) -> Vec<String> {
    let mut lines = Vec::new();
    for file in std::fs::read_dir(bob.data_dir().join("logs")).unwrap() {
        let raw = std::fs::read_to_string(file.unwrap().path()).unwrap();
        for line in raw.lines() {
            let line: Value = serde_json::from_str(line).unwrap();
            if line["event"] == "request-talk" {
                lines.push(line["message"].as_str().unwrap().to_owned());
            }
        }
    }
    lines
}

struct Two {
    alice: Running,
    bob: Running,
    /// Bob's device, which signs what he writes.
    key: AccountKey,
}

/// bob's phone: a hardware key, which alone writes words to an agent. alice's node, the org's root, holds it until
/// she signs it.
async fn bobs_phone(alice: &Running, bob: &Running) -> AccountKey {
    let key = AccountKey::generate();
    hardware_device_with(bob, "Phone", &key.public()).await;
    let held = agency_core::pending_root::waiting(&alice.node).unwrap();
    let ids: Vec<String> = held.iter().map(|one| one.id.clone()).collect();
    assert_eq!(ids.len(), 1, "{held:?}");
    alice.root_keys.ask_presence(true);
    agency_core::pending_root::sign_held(&alice.node, &id("acme"), &ids)
        .await
        .unwrap();
    alice.root_keys.ask_presence(false);
    deliver_due(&alice.node).await.unwrap();
    key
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
    let key = bobs_phone(&alice, &bob).await;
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

/// bob's node reads the team again, a second later: the same read at the same instant is a copy of one alice's node
/// already took, which it refuses.
async fn reads_again(bob: &Running) {
    bob.clock.advance(Duration::seconds(1));
    refresh_now(&bob.node).await.unwrap();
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
    reads_again(&two.bob).await;
}

async fn replies(two: &Two) {
    let reply = json!({ "request": "a-1", "text": "Because." });
    as_agent(&two.alice, "reply", reply).await;
    reads_again(&two.bob).await;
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

#[tokio::test]
async fn a_read_of_the_talk_that_fails_keeps_the_last_answer_and_every_record() {
    let (two, memory) = with_bobs_proposal().await;
    writes(&two, None).await;
    assert_eq!(seen(&two.bob, "a-1", "2030-01-01T00:00:00Z").await, 200);
    memory.lock().unwrap().team_turn_fails = true;

    reads_again(&two.bob).await;

    let after = read(&two.bob, APART).await;
    assert_eq!(
        after["inTalk"]["a-1"],
        json!({ "isUnread": false }),
        "{after}"
    );
    assert_eq!(kept(&two.bob), ["a-1"]);
}

#[tokio::test]
async fn what_was_given_of_the_talk_stays_through_a_failed_read_and_goes_when_none_is_given() {
    let (two, memory) = with_bobs_proposal().await;
    writes(&two, None).await;
    memory.lock().unwrap().team_turn_fails = true;
    reads_again(&two.bob).await;
    let failed = read(&two.bob, APART).await;
    memory.lock().unwrap().team_turn_fails = false;
    alice_gives_no_talk(&two);

    reads_again(&two.bob).await;

    let kept_one = &failed["inTalk"]["a-1"];
    assert_eq!(kept_one, &json!({ "isUnread": false }), "{failed}");
    assert_eq!(read(&two.bob, APART).await.get("inTalk"), None);
}

#[tokio::test]
async fn a_failed_read_of_the_talk_is_in_the_journal_without_the_other_nodes_words() {
    let (two, memory) = with_bobs_proposal().await;
    writes(&two, None).await;
    memory.lock().unwrap().team_turn_fails = true;

    reads_again(&two.bob).await;

    two.bob.clock.advance(Duration::seconds(1));
    let (_, answer) = federated(&two, &of_alice(&two, TALK)).await;
    assert!(answer.to_string().contains("no view"), "{answer}");
    let line = "the requests in talk of acme/app were not read: Refused";
    assert_eq!(said(&two.bob), [line]);
}

#[tokio::test]
async fn a_record_that_cannot_be_read_does_not_keep_the_view_from_being_taken() {
    let (two, _memory) = with_bobs_proposal().await;
    std::fs::write(two.bob.data_dir().join("request-seen.json"), "{").unwrap();
    let second = json!({
        "kind": "proposal",
        "title": "And a second?",
        "context": "Why it matters.",
        "to": "reviewer",
        "options": [{ "key": "a", "text": "Yes", "isRecommended": true }, { "key": "b", "text": "No" }],
    });
    assert_eq!(as_agent(&two.alice, "ask", second).await["id"], "a-2");

    reads_again(&two.bob).await;

    let snapshot = read(&two.bob, "/api/orgs/acme/teams/app/view").await;
    let requests = snapshot["view"]["requests"].as_array().unwrap();
    assert!(requests.iter().any(|one| one["id"] == "a-2"), "{snapshot}");
}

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
    // alice's own request, which bob wrote on and does not decide: it is not his to be given.
    {
        let mut state = memory.lock().unwrap();
        assert_eq!(state.asked.len(), 2);
        let thread = state.asked[0].thread.clone();
        state.asked[1].thread = thread;
        state.asked[1].waiting = Some(RequestTurn::Team);
    }

    two.bob.clock.advance(Duration::seconds(1));
    let (status, answer) = federated(&two, &of_alice(&two, TALK)).await;
    two.bob.clock.advance(Duration::seconds(1));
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
