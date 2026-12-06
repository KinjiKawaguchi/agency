//! Calls with an agent key, as `agency mcp --key` makes them (docs/protocol.md, "Agent keys").
use super::{body, id, Running};
use agency_adapters::files::DataDir;
use agency_core::agent_keys::{self, NewGrant, AHEAD_SECONDS};
use agency_proto::agent_call::{
    AgentCall, AUDIENCE_HEADER, DATE_HEADER, KEY_HEADER, SIGNATURE_HEADER,
};
use agency_proto::client::node_id;
use agency_proto::clock::{self, Duration};
use agency_proto::AccountKey;
use reqwest::{Method, StatusCode};
use serde_json::Value;
use std::sync::atomic::{AtomicI64, Ordering};

pub fn key(seed: u8) -> AccountKey {
    AccountKey::from_seed([seed; 32])
}

/// Grants the key of `seed` to `name` of acme/`team` on `running`'s node, for 30 days, as `agency agent-key add` does,
/// and moves its clock past the start, since a node takes no call signed less than `AHEAD_SECONDS` after it started.
pub fn grant_in(running: &Running, team: &str, seed: u8, name: &str) {
    grant_from(running, team, seed, name, &[]);
}

/// As `grant_in`, for a grant that takes calls only from `callers` (`agency agent-key add --from`), or from anywhere when
/// it names none.
pub fn grant_from(running: &Running, team: &str, seed: u8, name: &str, callers: &[&str]) {
    agent_keys::add_grant(
        &DataDir::new(running.data_dir()),
        NewGrant {
            org: id("acme"),
            team: id(team),
            participant: name.into(),
            public_key: key(seed).public(),
            days: 30,
            callers: callers.iter().map(|&caller| caller.to_owned()).collect(),
        },
        running.node.now(),
    )
    .unwrap();
    running.clock.advance(Duration::seconds(AHEAD_SECONDS));
}

pub fn audience(alice: &Running) -> String {
    node_id(&alice.node.config().url).expect("the test node's url is an origin")
}

/// A millisecond more for each call, so that no two calls of a test sign the same text.
pub static TICK: AtomicI64 = AtomicI64::new(0);

/// The headers of a call `key` signs, as `agency mcp --key` will send them.
pub struct Signed {
    pub key: String,
    pub date: String,
    pub audience: String,
    pub signature: String,
}

pub fn sign(alice: &Running, key: &AccountKey, method: &str, target: &str, body: &[u8]) -> Signed {
    let at = alice.node.now() + Duration::milliseconds(TICK.fetch_add(1, Ordering::Relaxed) % 1000);
    let date = clock::format_millis(at);
    let audience = audience(alice);
    let signature = AgentCall::new(method, target, body, &date, &audience).sign(key);
    Signed {
        key: String::from(key.public()),
        date,
        audience,
        signature,
    }
}

pub async fn send(
    alice: &Running,
    method: &str,
    target: &str,
    body: &[u8],
    signed: &Signed,
) -> (StatusCode, Value) {
    send_with(alice, method, target, body, signed, &[]).await
}

/// `send`, with more headers.
pub async fn send_with(
    alice: &Running,
    method: &str,
    target: &str,
    body: &[u8],
    signed: &Signed,
    more: &[(&str, &str)],
) -> (StatusCode, Value) {
    body_of(answer_to(alice, method, target, body, signed, more).await).await
}

/// The node's whole answer to the call, headers included.
pub async fn answer_to(
    alice: &Running,
    method: &str,
    target: &str,
    body: &[u8],
    signed: &Signed,
    more: &[(&str, &str)],
) -> reqwest::Response {
    let request = reqwest::Client::new()
        .request(
            Method::from_bytes(method.as_bytes()).unwrap(),
            format!("{}{target}", alice.url()),
        )
        .header(KEY_HEADER, &signed.key)
        .header(DATE_HEADER, &signed.date)
        .header(AUDIENCE_HEADER, &signed.audience)
        .header(SIGNATURE_HEADER, &signed.signature);
    let request = more.iter().fold(request, |request, (name, value)| {
        request.header(*name, *value)
    });
    let request = match body.is_empty() {
        true => request,
        false => request
            .header("content-type", "application/json")
            .body(body.to_vec()),
    };
    request.send().await.unwrap()
}

async fn body_of(response: reqwest::Response) -> (StatusCode, Value) {
    body(response).await
}

/// A call `key` signs for exactly what is sent.
pub async fn call(
    alice: &Running,
    seed: u8,
    method: &str,
    target: &str,
    body: &Value,
) -> (StatusCode, Value) {
    let bytes = match body {
        Value::Null => vec![],
        body => serde_json::to_vec(body).unwrap(),
    };
    let signed = sign(alice, &key(seed), method, target, &bytes);
    send(alice, method, target, &bytes, &signed).await
}
