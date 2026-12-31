//! A person puts off a request that waits for them ("Holding a request" in docs/protocol.md): it is listed apart only
//! for a client that asks, told by no notification while it is held, told once more when its time passes, and the
//! hold ends when the person takes it back or answers.
mod common;

use agency_adapters::files::DataDir;
use agency_adapters::memory::{AgentMessageGate, MemoryRuntime};
use agency_core::notice::NoticeKind;
use agency_core::push::notify_waiting;
use agency_core::views::refresh;
use agency_core::{members, orgs, teams};
use agency_proto::clock::Duration;
use agency_proto::view::RequestTurn;
use agency_proto::{Envelope, EnvelopeId, EnvelopeKind, Kind, Signed};
use common::guests::{call, with_guest, CAROL};
use common::talk::agent;
use common::{
    alice, answer, body, decide_as, device, for_bob, get, id, joined_bob, post, signed_answer,
    Running, ENVELOPES, TOKEN,
};
use reqwest::{Method, StatusCode};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

type Memory = Arc<Mutex<agency_adapters::memory::MemoryRuntimeState>>;

const VIEW: &str = "/api/orgs/acme/teams/app/view";
const APART: &str = "/api/orgs/acme/teams/app/view?holds=apart";
const TOKEN_A: &str = "ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12";

fn hold_path(request: &str) -> String {
    format!("/api/orgs/acme/teams/app/requests/{request}/hold")
}

async fn hold(running: &Running, request: &str, input: Value) -> (StatusCode, Value) {
    let call = post(running, &hold_path(request), &input).header("x-agency-token", TOKEN);
    body(call.send().await.unwrap()).await
}

async fn take_back(running: &Running, request: &str) -> (StatusCode, Value) {
    let url = format!("{}{}", running.url(), hold_path(request));
    let call = reqwest::Client::new()
        .delete(url)
        .header("x-agency-token", TOKEN);
    body(call.send().await.unwrap()).await
}

async fn read(running: &Running, path: &str) -> Value {
    let (status, snapshot) = body(get(running, path).send().await.unwrap()).await;
    assert_eq!(status, 200, "{snapshot}");
    snapshot
}

/// The requests the person is asked for now, and the ones they put off.
async fn lists(running: &Running) -> (Value, Vec<String>) {
    let snapshot = read(running, APART).await;
    let held = snapshot["held"].as_object().into_iter().flatten();
    (
        snapshot["mine"].clone(),
        held.map(|(id, _)| id.clone()).collect(),
    )
}

fn kept(running: &Running) -> Value {
    let path = running.data_dir().join("request-holds.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn kept_requests(running: &Running) -> Vec<String> {
    let teams = kept(running)["teams"].as_object().cloned().unwrap();
    teams
        .values()
        .flat_map(|of_team| of_team.as_object().unwrap().keys().cloned())
        .collect()
}

fn file_request(memory: &Memory, request: &str) {
    let mut state = memory.lock().unwrap();
    state.requests.push((request.into(), "Another key?".into()));
}

#[tokio::test]
async fn a_held_request_is_listed_apart_only_for_a_client_that_asks() {
    let (alice, _memory) = alice().await;

    let (status, answer) = hold(&alice, "r-1", json!({})).await;

    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer, json!({ "at": "2026-11-24T12:00:00Z" }));
    let whole = read(&alice, VIEW).await;
    assert_eq!(whole["mine"], json!(["r-1"]), "a client without holds");
    assert_eq!(whole.get("held"), None);
    let apart = read(&alice, APART).await;
    assert_eq!(apart["mine"], json!([]));
    assert_eq!(apart["held"], json!({ "r-1": answer }));
    assert_eq!(apart["view"]["requests"][0]["id"], "r-1");

    assert_eq!(take_back(&alice, "r-1").await, (StatusCode::OK, json!({})));
    assert_eq!(lists(&alice).await, (json!(["r-1"]), vec![]));
    assert_eq!(take_back(&alice, "r-1").await, (StatusCode::OK, json!({})));
}

#[tokio::test]
async fn a_hold_keeps_the_app_the_call_names_and_nothing_else_of_the_header() {
    let (alice, _memory) = alice().await;
    let named = |header: &str| {
        post(&alice, &hold_path("r-1"), &json!({}))
            .header("x-agency-token", TOKEN)
            .header("x-agency-client", header.to_owned())
    };

    // As `ClientIdentity` of the Apple apps and of the desktop app, and `AppRelease` of the Android app, write it.
    for (header, kept) in [
        ("ios/0.9.0 (202611261830)", "ios 0.9.0"),
        ("macos/0.9.0 (202611261830)", "macos 0.9.0"),
        ("android/0.1.0 (1)", "android 0.1.0"),
        ("windows/0.1.0 (7)", "windows 0.1.0"),
        ("linux/0.1.0", "linux 0.1.0"),
    ] {
        let (status, answer) = body(named(header).send().await.unwrap()).await;
        assert_eq!(status, 200, "{header}: {answer}");
        assert_eq!(answer["claimedClient"], kept, "{header}");
    }

    let (status, answer) = body(named("some words of a caller").send().await.unwrap()).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer.get("claimedClient"), None);
    // The web client sends no such header.
    let (status, answer) = hold(&alice, "r-1", json!({})).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer.get("claimedClient"), None);
}

#[tokio::test]
async fn what_does_not_wait_for_the_caller_and_a_time_out_of_range_are_refused() {
    let (alice, _memory) = alice().await;

    assert_eq!(hold(&alice, "r-9", json!({})).await.0, 404);
    for until in [
        "2026-11-24T12:00:00Z",
        "2026-11-23T12:00:00Z",
        "2027-11-26T12:00:00Z",
    ] {
        let (status, answer) = hold(&alice, "r-1", json!({ "until": until })).await;
        assert_eq!(status, 400, "{until}: {answer}");
    }
    assert_eq!(hold(&alice, "r-1", json!({ "untill": "x" })).await.0, 400);
    let (status, _) = body(
        get(&alice, &format!("{VIEW}?holds=gone"))
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(lists(&alice).await, (json!(["r-1"]), vec![]));
}

#[tokio::test]
async fn a_hold_with_a_time_ends_when_the_time_passes() {
    let (alice, _memory) = alice().await;
    let until = json!({ "until": "2026-11-24T13:00:00Z" });
    assert_eq!(hold(&alice, "r-1", until).await.0, 200);

    alice.clock.advance(Duration::minutes(59));
    assert_eq!(lists(&alice).await, (json!([]), vec!["r-1".to_owned()]));

    alice.clock.advance(Duration::minutes(1));
    assert_eq!(lists(&alice).await, (json!(["r-1"]), vec![]));
}

#[tokio::test]
async fn answering_with_a_device_of_the_node_ends_the_hold_of_that_request_alone() {
    let (alice, memory) = alice().await;
    let key = device(&alice).await;
    file_request(&memory, "r-2");
    assert_eq!(hold(&alice, "r-1", json!({})).await.0, 200);
    assert_eq!(hold(&alice, "r-2", json!({})).await.0, 200);

    decide_as(&alice, &key, "r-1", answer("yes")).await.unwrap();

    assert_eq!(kept_requests(&alice), vec!["r-2".to_owned()]);
}

#[tokio::test]
async fn answering_through_the_client_api_ends_the_hold() {
    let (alice, _memory) = alice().await;
    let key = device(&alice).await;
    assert_eq!(hold(&alice, "r-1", json!({})).await.0, 200);

    let envelope = json!({ "envelope": signed_answer(&alice, &key, "r-1", "yes") });
    let call = post(&alice, "/api/orgs/acme/teams/app/envelopes", &envelope)
        .header("x-agency-token", TOKEN);
    let (status, result) = body(call.send().await.unwrap()).await;

    assert_eq!(status, 202, "{result}");
    assert_eq!(result, json!({ "outcome": "queued" }));
    assert_eq!(kept_requests(&alice), Vec::<String>::new());
}

/// Holds `request` while the team's runtime keeps the view waiting, and answers `answered` through the Client API
/// before the view comes. Gives the status of the hold.
async fn held_while_answering(
    running: &Running,
    memory: &Memory,
    request: &str,
    answered: &str,
) -> StatusCode {
    let key = device(running).await;
    let gate = AgentMessageGate::default();
    memory.lock().unwrap().view_gate = Some(gate.clone());
    let call = post(running, &hold_path(request), &json!({})).header("x-agency-token", TOKEN);
    let holding = tokio::spawn(call.send());
    gate.entered.notified().await;

    let envelope = json!({ "envelope": signed_answer(running, &key, answered, "yes") });
    let call = post(running, "/api/orgs/acme/teams/app/envelopes", &envelope)
        .header("x-agency-token", TOKEN);
    let (status, result) = body(call.send().await.unwrap()).await;
    assert_eq!(status, 202, "{result}");
    gate.release.notify_one();

    holding.await.unwrap().unwrap().status()
}

#[tokio::test]
async fn an_answer_taken_while_the_hold_is_being_set_leaves_no_hold() {
    let (alice, memory) = alice().await;

    let status = held_while_answering(&alice, &memory, "r-1", "r-1").await;

    assert_eq!(status, 409);
    assert!(!alice.data_dir().join("request-holds.json").exists());
}

#[tokio::test]
async fn an_answer_to_another_request_does_not_refuse_a_hold_being_set() {
    let (alice, memory) = alice().await;
    file_request(&memory, "r-2");

    let status = held_while_answering(&alice, &memory, "r-2", "r-1").await;

    assert_eq!(status, 200);
    assert_eq!(kept_requests(&alice), vec!["r-2".to_owned()]);
}

fn scopes(running: &Running) -> Vec<String> {
    kept(running)["teams"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect()
}

/// `with_guest`, where alice holds r-1 and carol holds r-2.
async fn both_holding() -> Running {
    let (alice, _laptop) = with_guest().await;
    for (email, request) in [("alice@example.com", "r-1"), (CAROL, "r-2")] {
        let path = hold_path(request);
        let (status, answer) = call(&alice, Method::POST, &path, email, Some(json!({}))).await;
        assert_eq!(status, 200, "{request}: {answer}");
    }
    assert_eq!(scopes(&alice), ["alice/acme/app", "carol/acme/app"]);
    alice
}

/// Adds a hold under `scope` to the record, as of a team that alice's node does not have.
fn also_kept(running: &Running, scope: &str) {
    let mut record = kept(running);
    let hold = record["teams"]["carol/acme/app"].clone();
    record["teams"][scope] = hold;
    let path = running.data_dir().join("request-holds.json");
    std::fs::write(path, record.to_string()).unwrap();
}

#[tokio::test]
async fn a_removed_member_leaves_no_hold() {
    let alice = both_holding().await;
    also_kept(&alice, "carol/other/app");
    alice
        .node
        .update_config(|config| config.teams.iter_mut().for_each(|team| team.people.clear()))
        .unwrap();

    members::remove_member(&alice.node, &id("acme"), &id("carol")).unwrap();

    assert_eq!(scopes(&alice), ["alice/acme/app", "carol/other/app"]);
}

#[tokio::test]
async fn a_member_turned_into_a_seat_leaves_no_hold() {
    let alice = both_holding().await;

    members::remove_member_to_seat(&alice.node, &id("acme"), &id("carol"), &[]).unwrap();

    assert_eq!(scopes(&alice), ["alice/acme/app"]);
}

#[tokio::test]
async fn a_team_taken_out_of_the_org_leaves_no_hold() {
    let alice = both_holding().await;
    also_kept(&alice, "alice/acme/web");
    also_kept(&alice, "alice/other/app");
    alice
        .node
        .update_config(|config| config.teams.clear())
        .unwrap();

    teams::remove(&alice.node, &id("acme"), &id("app")).unwrap();

    assert_eq!(scopes(&alice), ["alice/acme/web", "alice/other/app"]);
}

#[tokio::test]
async fn a_node_that_cannot_read_its_holds_removes_no_member_and_no_team() {
    let (alice, _laptop) = with_guest().await;
    alice
        .node
        .update_config(|config| config.teams.clear())
        .unwrap();
    let path = alice.data_dir().join("request-holds.json");
    std::fs::write(&path, b"{ not json").unwrap();
    let version = || {
        let kept = alice.node.store().load_org(&id("acme")).unwrap();
        kept.unwrap().body.version
    };
    let before = version();

    assert!(members::remove_member_to_seat(&alice.node, &id("acme"), &id("carol"), &[]).is_err());
    assert!(teams::remove(&alice.node, &id("acme"), &id("app")).is_err());

    assert_eq!(version(), before, "nothing was signed");
}

#[tokio::test]
async fn a_forgotten_org_leaves_no_hold_and_another_orgs_stays() {
    let (alice, _memory) = alice().await;
    orgs::create(&alice.node, id("other"), "Other".into()).unwrap();
    let hold = json!({ "at": "2026-11-24T12:00:00Z", "answerWith": { "kind": "answer", "target": "r-1" } });
    let record = json!({ "teams": {
        "alice/acme/app": { "r-1": hold },
        "alice/other/app": { "r-1": hold },
    } });
    let path = alice.data_dir().join("request-holds.json");
    std::fs::write(path, record.to_string()).unwrap();

    orgs::forget(&alice.node, &id("other")).unwrap();

    assert_eq!(scopes(&alice), ["alice/acme/app"]);
}

#[tokio::test]
async fn the_hold_of_a_request_that_is_gone_is_dropped_when_another_is_held() {
    let (alice, memory) = alice().await;
    assert_eq!(hold(&alice, "r-1", json!({})).await.0, 200);
    file_request(&memory, "r-2");
    memory
        .lock()
        .unwrap()
        .requests
        .retain(|(id, _)| id != "r-1");

    assert_eq!(hold(&alice, "r-2", json!({})).await.0, 200);
    assert_eq!(
        kept_requests(&alice),
        vec!["r-1".to_owned(), "r-2".to_owned()],
        "a view older than a request does not list it"
    );

    alice.clock.advance(Duration::minutes(10));
    assert_eq!(hold(&alice, "r-2", json!({})).await.0, 200);

    assert_eq!(kept_requests(&alice), vec!["r-2".to_owned()]);
}

#[tokio::test]
async fn a_team_takes_two_hundred_holds_of_one_person_and_no_more() {
    let (alice, memory) = alice().await;
    for one in 2..=201 {
        file_request(&memory, &format!("r-{one}"));
    }
    for one in 1..=200 {
        let (status, answer) = hold(&alice, &format!("r-{one}"), json!({})).await;
        assert_eq!(status, 200, "r-{one}: {answer}");
    }

    assert_eq!(hold(&alice, "r-201", json!({})).await.0, 409);
    assert_eq!(hold(&alice, "r-1", json!({})).await.0, 200, "replaced");
    assert_eq!(take_back(&alice, "r-1").await.0, 200);
    assert_eq!(hold(&alice, "r-201", json!({})).await.0, 200);
}

#[tokio::test]
async fn a_hold_whose_time_has_passed_is_not_one_of_the_two_hundred() {
    let (alice, memory) = alice().await;
    for one in 2..=201 {
        file_request(&memory, &format!("r-{one}"));
    }
    let soon = json!({ "until": "2026-11-24T13:00:00Z" });
    assert_eq!(hold(&alice, "r-1", soon).await.0, 200);
    alice.clock.advance(Duration::hours(1));

    for one in 2..=201 {
        let (status, answer) = hold(&alice, &format!("r-{one}"), json!({})).await;
        assert_eq!(status, 200, "r-{one}: {answer}");
    }

    assert_eq!(hold(&alice, "r-1", json!({})).await.0, 409, "an ended one");
}

#[tokio::test]
async fn a_record_that_cannot_be_read_refuses_a_new_hold_and_is_left_as_it_is() {
    let (alice, _memory) = alice().await;
    let path = alice.data_dir().join("request-holds.json");
    std::fs::write(&path, b"{ not json").unwrap();

    assert_eq!(hold(&alice, "r-1", json!({})).await.0, 500);
    assert_eq!(std::fs::read(&path).unwrap(), b"{ not json");
    assert_eq!(read(&alice, VIEW).await["mine"], json!(["r-1"]));
}

/// The requests the node told of since `from`, with the badge each notice carried.
fn told(running: &Running, from: usize) -> Vec<(String, u32)> {
    let sent = running.notifier.0.lock().unwrap().sent.clone();
    sent.into_iter()
        .skip(from)
        .filter_map(|(_, notice)| match notice.kind {
            NoticeKind::Request { request, .. } => Some((request, notice.badge)),
            _ => None,
        })
        .collect()
}

/// Alice with a token for requests, after the first pass, which only records that r-1 waits.
async fn with_token() -> (Running, Memory) {
    let (alice, memory) = alice().await;
    registers(&alice).await;
    (alice, memory)
}

/// Registers a token for requests and makes the first pass, which only records what waits.
async fn registers(running: &Running) {
    let input = json!({ "token": TOKEN_A, "environment": "sandbox", "label": "iPhone" });
    let call = post(running, "/api/push/tokens", &input).header("x-agency-token", TOKEN);
    assert_eq!(call.send().await.unwrap().status(), 200);
    notify_waiting(&running.node).await.unwrap();
}

/// The node of `running` opened again on its data directory, as after a restart. It has the same clock, runtime and
/// notifier.
fn started_again(running: &Running, memory: &Memory) -> Arc<agency_core::Node> {
    let overrides = agency_node::Overrides {
        runtime: Some(Arc::new(MemoryRuntime(memory.clone()))),
        clock: Some(Arc::new(running.clock.clone())),
        notifier: Some(Arc::new(running.notifier.clone())),
        delivery: Some(Arc::new(running.delivery.clone())),
        root_keys: Some(running.root_keys.clone()),
        ..agency_node::Overrides::default()
    };
    let data = DataDir::new(running.data_dir());
    agency_node::open(data, overrides).unwrap().node
}

#[tokio::test]
async fn a_held_request_is_told_by_no_notice_and_counted_by_no_badge() {
    let (alice, memory) = with_token().await;
    file_request(&memory, "r-2");
    assert_eq!(hold(&alice, "r-2", json!({})).await.0, 200);

    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(told(&alice, 0), vec![]);

    file_request(&memory, "r-3");
    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(told(&alice, 0), vec![("r-3".to_owned(), 2)], "r-1 and r-3");
}

#[tokio::test]
async fn a_request_whose_hold_time_has_passed_is_told_once_more() {
    let (alice, _memory) = with_token().await;
    let until = json!({ "until": "2026-11-24T13:00:00Z" });
    assert_eq!(hold(&alice, "r-1", until).await.0, 200);
    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(told(&alice, 0), vec![]);

    alice.clock.advance(Duration::hours(1));
    notify_waiting(&alice.node).await.unwrap();
    notify_waiting(&alice.node).await.unwrap();

    assert_eq!(told(&alice, 0), vec![("r-1".to_owned(), 1)]);
}

#[tokio::test]
async fn a_hold_outlasts_a_restart_and_its_request_stays_out_of_notices_and_badge() {
    let (alice, memory) = with_token().await;
    assert_eq!(hold(&alice, "r-1", json!({})).await.0, 200);
    file_request(&memory, "r-2");

    notify_waiting(&started_again(&alice, &memory))
        .await
        .unwrap();

    assert_eq!(told(&alice, 0), vec![("r-2".to_owned(), 1)], "r-2 alone");
}

#[tokio::test]
async fn a_hold_whose_time_passed_while_the_node_was_off_is_told_once_after_it_starts() {
    let (alice, memory) = with_token().await;
    let until = json!({ "until": "2026-11-24T13:00:00Z" });
    assert_eq!(hold(&alice, "r-1", until).await.0, 200);
    alice.clock.advance(Duration::hours(5));

    let started = started_again(&alice, &memory);
    notify_waiting(&started).await.unwrap();
    notify_waiting(&started).await.unwrap();
    notify_waiting(&started_again(&alice, &memory))
        .await
        .unwrap();

    assert_eq!(told(&alice, 0), vec![("r-1".to_owned(), 1)]);
}

#[tokio::test]
async fn the_hold_of_a_closed_request_is_dropped_without_a_call_of_the_person() {
    let (alice, memory) = with_token().await;
    assert_eq!(hold(&alice, "r-1", json!({})).await.0, 200);
    memory.lock().unwrap().requests.clear();

    alice.clock.advance(Duration::minutes(9));
    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(kept_requests(&alice), ["r-1"], "it may be a slow read");

    alice.clock.advance(Duration::minutes(1));
    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(kept_requests(&alice), Vec::<String>::new());
}

#[tokio::test]
async fn taking_a_hold_back_tells_nothing_again() {
    let (alice, memory) = with_token().await;
    file_request(&memory, "r-2");
    notify_waiting(&alice.node).await.unwrap();
    let before = told(&alice, 0).len();
    assert_eq!(hold(&alice, "r-2", json!({})).await.0, 200);
    notify_waiting(&alice.node).await.unwrap();

    assert_eq!(take_back(&alice, "r-2").await.0, 200);
    notify_waiting(&alice.node).await.unwrap();

    assert_eq!(told(&alice, before), vec![]);
}

#[tokio::test]
async fn a_hold_is_of_the_person_who_set_it() {
    let (alice, _laptop) = with_guest().await;
    let guest_view = |path: &'static str| call(&alice, Method::GET, path, CAROL, None);

    let (status, answer) = call(
        &alice,
        Method::POST,
        &hold_path("r-1"),
        CAROL,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 404, "the owner's request: {answer}");
    let (status, answer) = call(
        &alice,
        Method::POST,
        &hold_path("r-2"),
        "alice@example.com",
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 404, "the guest's, which the owner reads: {answer}");
    let (_, apart) = guest_view(APART).await;
    assert_eq!(
        apart["mine"],
        json!(["r-2"]),
        "the guest's list is as it was"
    );
    assert_eq!(apart.get("held"), None);
    let (status, answer) = call(
        &alice,
        Method::POST,
        &hold_path("r-2"),
        CAROL,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200, "{answer}");

    let (_, apart) = guest_view(APART).await;
    assert_eq!(apart["mine"], json!([]));
    assert_eq!(apart["held"]["r-2"], answer);
    assert_eq!(kept(&alice)["teams"].as_object().unwrap().len(), 1);
    assert!(kept(&alice)["teams"]["carol/acme/app"]["r-2"].is_object());

    let (status, _) = call(&alice, Method::DELETE, &hold_path("r-2"), CAROL, None).await;
    assert_eq!(status, 200);
    let (_, apart) = guest_view(APART).await;
    assert_eq!(apart["mine"], json!(["r-2"]));
}

/// Two people each hold the request that waits for them. One answers: only that person's hold ends.
#[tokio::test]
async fn an_answer_ends_the_hold_of_the_one_who_answered_and_leaves_the_other_persons() {
    let (alice, laptop) = with_guest().await;
    for (email, request) in [("alice@example.com", "r-1"), (CAROL, "r-2")] {
        let path = hold_path(request);
        let (status, answer) = call(&alice, Method::POST, &path, email, Some(json!({}))).await;
        assert_eq!(status, 200, "{request}: {answer}");
    }

    let envelope = Envelope {
        id: EnvelopeId::from_bytes([0x57; 16]),
        kind: EnvelopeKind::Answer,
        org: id("acme"),
        team: id("app"),
        target: "r-2".into(),
        payload: answer("yes"),
        account: id("carol"),
        at: alice.node.now_text(),
    };
    let device = laptop.public().device_id();
    let signed = Signed::sign(Kind::Envelope, envelope, device, &laptop).unwrap();
    let body = json!({ "envelope": signed });
    let (status, result) = call(&alice, Method::POST, ENVELOPES, CAROL, Some(body)).await;

    assert_eq!(status, 202, "{result}");
    assert_eq!(kept_requests(&alice), vec!["r-1".to_owned()]);
    assert!(kept(&alice)["teams"]["alice/acme/app"]["r-1"].is_object());
}

/// Files `a-1`, a question of the team's agent, whose turn the runtime can give to either side.
async fn ask(running: &Running, memory: &Memory) {
    memory.lock().unwrap().people = vec![agent("backend")];
    let question = json!({ "kind": "question", "title": "May I merge?", "context": "Why." });
    let path = "/api/orgs/acme/teams/app/agents/backend/ask";
    let call = post(running, path, &question).header("x-agency-token", TOKEN);
    assert_eq!(call.send().await.unwrap().status(), 200);
}

/// As the runtime has `a-1` once another answerer has commented, or its author has replied.
fn give_turn(memory: &Memory, turn: RequestTurn) {
    memory.lock().unwrap().asked[0].waiting = Some(turn);
}

#[tokio::test]
async fn a_hold_outlasts_a_turn_with_the_team() {
    let (alice, memory) = alice().await;
    ask(&alice, &memory).await;
    assert_eq!(hold(&alice, "a-1", json!({})).await.0, 200);
    give_turn(&memory, RequestTurn::Team);
    alice.clock.advance(Duration::minutes(10));

    assert_eq!(hold(&alice, "r-1", json!({})).await.0, 200);

    assert_eq!(kept_requests(&alice), ["a-1", "r-1"]);
    give_turn(&memory, RequestTurn::Owner);
    let held = vec!["a-1".to_owned(), "r-1".to_owned()];
    assert_eq!(lists(&alice).await, (json!([]), held));
}

#[tokio::test]
async fn a_hold_time_that_passes_on_the_team_s_turn_is_told_when_the_request_comes_back() {
    let (alice, memory) = with_token().await;
    ask(&alice, &memory).await;
    notify_waiting(&alice.node).await.unwrap();
    let until = json!({ "until": "2026-11-24T13:00:00Z" });
    assert_eq!(hold(&alice, "a-1", until).await.0, 200);
    give_turn(&memory, RequestTurn::Team);
    alice.clock.advance(Duration::hours(1));
    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(told(&alice, 0), vec![("a-1".to_owned(), 2)], "before");

    give_turn(&memory, RequestTurn::Owner);
    notify_waiting(&alice.node).await.unwrap();
    notify_waiting(&alice.node).await.unwrap();

    assert_eq!(told(&alice, 1), vec![("a-1".to_owned(), 2)]);
}

#[tokio::test]
async fn a_hold_of_a_request_another_node_stops_listing_is_kept_for_thirty_days() {
    let (alice, memory) = alice().await;
    let bob = joined_bob(&alice).await;
    for_bob(&alice, &memory, "r-1");
    refresh(&bob.node).await.unwrap();
    assert_eq!(hold(&bob, "r-1", json!({})).await.0, 200);
    memory.lock().unwrap().requests.clear();
    refresh(&bob.node).await.unwrap();

    bob.clock.advance(Duration::days(29));
    notify_waiting(&bob.node).await.unwrap();
    assert_eq!(kept_requests(&bob), ["r-1"]);

    bob.clock.advance(Duration::days(1));
    notify_waiting(&bob.node).await.unwrap();
    assert_eq!(kept_requests(&bob), Vec::<String>::new());
}

/// bob, whose node reads acme/app from alice's, with `r-1` waiting for him and a token for requests.
async fn bob_elsewhere() -> (Running, Running, Memory) {
    let (alice, memory) = alice().await;
    let bob = joined_bob(&alice).await;
    for_bob(&alice, &memory, "r-1");
    refresh(&bob.node).await.unwrap();
    registers(&bob).await;
    (alice, bob, memory)
}

#[tokio::test]
async fn a_request_of_a_team_on_another_node_is_held_apart_and_told_once_when_its_time_passes() {
    let (_alice, bob, _memory) = bob_elsewhere().await;
    let until = json!({ "until": "2026-11-24T13:00:00Z" });
    assert_eq!(hold(&bob, "r-1", until).await.0, 200);
    notify_waiting(&bob.node).await.unwrap();
    assert_eq!(lists(&bob).await, (json!([]), vec!["r-1".to_owned()]));
    assert_eq!(told(&bob, 0), vec![], "while it is held");

    bob.clock.advance(Duration::hours(1));
    notify_waiting(&bob.node).await.unwrap();
    notify_waiting(&bob.node).await.unwrap();

    assert_eq!(lists(&bob).await, (json!(["r-1"]), vec![]));
    assert_eq!(told(&bob, 0), vec![("r-1".to_owned(), 1)]);
}

#[tokio::test]
async fn a_held_request_of_a_team_on_another_node_comes_back_when_what_it_asks_changes() {
    let (_alice, bob, memory) = bob_elsewhere().await;
    assert_eq!(hold(&bob, "r-1", json!({})).await.0, 200);
    memory.lock().unwrap().requests[0].1 = "Another question?".into();
    bob.clock.advance(Duration::seconds(1));
    refresh(&bob.node).await.unwrap();

    let snapshot = read(&bob, APART).await;
    notify_waiting(&bob.node).await.unwrap();
    notify_waiting(&bob.node).await.unwrap();

    assert_eq!(snapshot["changed"], json!(["r-1"]));
    assert_eq!(snapshot["mine"], json!(["r-1"]));
    assert!(snapshot.get("held").is_none());
    assert_eq!(told(&bob, 0), vec![("r-1".to_owned(), 1)]);
}
