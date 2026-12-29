//! The push store is read whole or the read fails (agency#2905): the push tokens, the browsers' subscriptions, the
//! requests told of, the retries and the desk refresh that are there and cannot be read are never taken for none.
//! A pass that cannot read them fails before it sends anything, so it never sends the same notice again at the next
//! one; a registration, a removal or a list fails instead of writing over the file or answering an empty list.
mod common;

use agency_core::members::remove_member;
use agency_core::push::notify_waiting;
use agency_proto::client::VapidKey;
use agency_proto::Id;
use common::guests::{with_guest, CAROL};
use common::{alice, body, id, Running, TOKEN};
use serde_json::{json, Value};
use std::path::PathBuf;

const BROKEN: &str = "[ not a list";
const TOKEN_HEX: &str = "ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12";
const P256DH: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
const AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";
type Memory = std::sync::Arc<std::sync::Mutex<agency_adapters::memory::MemoryRuntimeState>>;

fn file(alice: &Running, name: &str) -> PathBuf {
    alice.data_dir().join(name)
}

/// Writes what cannot be read in place of `name`, and gives what was there (none when nothing was).
fn broken(alice: &Running, name: &str) -> Option<String> {
    let path = file(alice, name);
    let before = std::fs::read_to_string(&path).ok();
    std::fs::write(&path, BROKEN).unwrap();
    before
}

/// Puts back what `broken` replaced.
fn mended(alice: &Running, name: &str, before: Option<String>) {
    let path = file(alice, name);
    match before {
        Some(text) => std::fs::write(&path, text).unwrap(),
        None => std::fs::remove_file(&path).unwrap(),
    }
}

fn is_kept(alice: &Running, name: &str) -> bool {
    std::fs::read_to_string(file(alice, name)).unwrap() == BROKEN
}

fn says_it_could_not_be_read(error: &agency_core::Error, name: &str) {
    assert_eq!(error.kind, agency_core::ErrorKind::Internal, "{error:?}");
    assert!(error.message.contains(name), "names the file: {error:?}");
    assert!(error.message.contains("could not be read"), "{error:?}");
    assert!(
        !error.message.contains("not a list"),
        "what it holds is not in it: {error:?}"
    );
}

fn sent(alice: &Running) -> usize {
    let state = alice.notifier.0.lock().unwrap();
    state.sent.len() + state.sent_web.len()
}

async fn call(
    alice: &Running,
    method: reqwest::Method,
    path: &str,
    input: Option<Value>,
) -> (u16, Value) {
    let url = format!("{}{path}", alice.url());
    let mut request = reqwest::Client::new()
        .request(method, url)
        .header("x-agency-token", TOKEN);
    if let Some(input) = input {
        request = request.json(&input);
    }
    let (status, answer) = body(request.send().await.unwrap()).await;
    (status.as_u16(), answer)
}

fn token_input() -> Value {
    json!({ "token": TOKEN_HEX, "environment": "sandbox", "label": "iPhone" })
}

fn browser_input() -> Value {
    json!({ "endpoint": "https://fcm.googleapis.com/fcm/send/one", "p256dh": P256DH, "auth": AUTH, "label": "Firefox" })
}

/// A node with a phone and a browser that want requests, past its first pass, and a request that started waiting
/// after it: the next pass has something to send.
async fn with_a_request_to_send() -> (Running, Memory) {
    let (alice, memory) = alice().await;
    alice.notifier.0.lock().unwrap().web_key = Some(VapidKey {
        public_key: "BPublic".into(),
        key_id: "key-one".into(),
    });
    let (status, answer) = call(
        &alice,
        reqwest::Method::POST,
        "/api/push/tokens",
        Some(token_input()),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let (status, answer) = call(
        &alice,
        reqwest::Method::POST,
        "/api/push/subscriptions",
        Some(browser_input()),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    notify_waiting(&alice.node).await.unwrap();
    memory
        .lock()
        .unwrap()
        .requests
        .push(("r-2".into(), "Deploy".into()));
    (alice, memory)
}

/// A pass while `name` cannot be read fails naming it, sends nothing and keeps the file; once it reads, the next pass
/// sends the request, so the one that failed had something to send.
async fn a_pass_sends_nothing_while(name: &str) {
    let (alice, _memory) = with_a_request_to_send().await;
    let before = broken(&alice, name);
    let sent_before = sent(&alice);

    let error = notify_waiting(&alice.node).await.unwrap_err();
    says_it_could_not_be_read(&error, name);
    assert_eq!(sent(&alice), sent_before, "nothing was sent");
    assert!(is_kept(&alice, name), "{name} was not written over");

    mended(&alice, name, before);
    notify_waiting(&alice.node).await.unwrap();
    assert!(
        sent(&alice) > sent_before,
        "the request is sent once {name} reads"
    );
}

#[tokio::test]
async fn a_pass_sends_nothing_while_the_push_tokens_cannot_be_read() {
    a_pass_sends_nothing_while("push-tokens.json").await;
}

#[tokio::test]
async fn a_pass_sends_nothing_while_the_browsers_subscriptions_cannot_be_read() {
    a_pass_sends_nothing_while("web-push-subscriptions.json").await;
}

#[tokio::test]
async fn a_pass_sends_nothing_while_the_requests_told_of_cannot_be_read() {
    a_pass_sends_nothing_while("notified.json").await;
}

#[tokio::test]
async fn a_pass_sends_nothing_while_the_retries_cannot_be_read() {
    a_pass_sends_nothing_while("push-retries.json").await;
}

/// The desk refresh is read after the notices are sent and their keys kept: the pass fails, and the next one sends
/// none of them again.
#[tokio::test]
async fn a_pass_fails_while_the_desk_refresh_cannot_be_read_and_sends_no_notice_twice() {
    let (alice, _memory) = with_a_request_to_send().await;
    broken(&alice, "desk-refresh.json");

    let error = notify_waiting(&alice.node).await.unwrap_err();
    says_it_could_not_be_read(&error, "desk-refresh.json");
    let after_first = sent(&alice);
    let error = notify_waiting(&alice.node).await.unwrap_err();
    says_it_could_not_be_read(&error, "desk-refresh.json");
    assert_eq!(sent(&alice), after_first, "nothing was sent twice");
    assert!(is_kept(&alice, "desk-refresh.json"));
}

/// Each route of the push registrations: a list, a registration and a removal.
async fn each_route_fails_while(name: &str, path: &str, input: Value, one: &str) {
    let (alice, _memory) = with_a_request_to_send().await;
    broken(&alice, name);
    let requests = [
        (reqwest::Method::GET, path.to_owned(), None),
        (reqwest::Method::POST, path.to_owned(), Some(input)),
        (reqwest::Method::DELETE, format!("{path}/{one}"), None),
    ];
    for (method, path, input) in requests {
        let (status, answer) = call(&alice, method.clone(), &path, input).await;
        assert_eq!(status, 500, "{method} {path}: {answer}");
        assert!(
            answer.to_string().contains(name),
            "{method} {path} names the file: {answer}"
        );
        assert!(
            is_kept(&alice, name),
            "{method} {path} did not write over {name}"
        );
    }
}

#[tokio::test]
async fn the_routes_of_the_push_tokens_fail_while_the_tokens_cannot_be_read() {
    each_route_fails_while(
        "push-tokens.json",
        "/api/push/tokens",
        token_input(),
        TOKEN_HEX,
    )
    .await;
}

#[tokio::test]
async fn the_routes_of_the_subscriptions_fail_while_the_subscriptions_cannot_be_read() {
    let one = "0".repeat(16);
    each_route_fails_while(
        "web-push-subscriptions.json",
        "/api/push/subscriptions",
        browser_input(),
        &one,
    )
    .await;
}

fn acme() -> Id {
    id("acme")
}

/// The registrations are read before the version without the member is signed: a removal that cannot read them
/// removes no one, instead of a member whose registrations stay behind.
#[tokio::test]
async fn a_hosted_member_is_not_removed_while_the_push_registrations_cannot_be_read() {
    for name in ["push-tokens.json", "web-push-subscriptions.json"] {
        let (alice, _) = with_guest().await;
        let (status, answer) = common::guests::call(
            &alice,
            reqwest::Method::POST,
            "/api/push/tokens",
            CAROL,
            Some(token_input()),
        )
        .await;
        assert_eq!(status, 200, "{answer}");
        alice
            .node
            .update_config(|config| config.teams.iter_mut().for_each(|team| team.people.clear()))
            .unwrap();
        let version = alice.node.store().load_org(&acme()).unwrap().unwrap();
        std::fs::write(file(&alice, name), BROKEN).unwrap();

        let error = remove_member(&alice.node, &acme(), &id("carol")).unwrap_err();
        says_it_could_not_be_read(&error, name);
        assert_eq!(
            alice.node.store().load_org(&acme()).unwrap().unwrap(),
            version,
            "{name}: no version was signed"
        );
        assert!(is_kept(&alice, name));
    }
}
