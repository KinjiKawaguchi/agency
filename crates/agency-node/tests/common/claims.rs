//! A seat's claim as the owner's app meets it: dave's claim waiting on alice's node, which is behind Access, and
//! requests signed in through it.
use super::access::{access_token, PUBLIC_HOST};
use super::guests::with_guest;
use super::{id, Running, TOKEN};
use agency_core::{claims, seats};
use agency_proto::claim::ClaimInput;
use agency_proto::seat::Seat;
use agency_proto::AccountKey;
use reqwest::Method;
use serde_json::Value;

pub const OWNER: &str = "alice@example.com";
pub const DAVE: &str = "dave@example.com";

pub fn phone() -> AccountKey {
    AccountKey::from_seed([0x71; 32])
}

/// A request signed in as `email`, with the write token or without it.
pub async fn call(
    running: &Running,
    method: Method,
    path: &str,
    email: &str,
    body: Option<Value>,
    with_token: bool,
) -> (u16, Value) {
    let mut request = reqwest::Client::new()
        .request(method, format!("{}{path}", running.url()))
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1")
        .header("cf-access-jwt-assertion", access_token(email, |_| {}));
    if with_token {
        request = request.header("x-agency-token", TOKEN);
    }
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

pub async fn owner(
    running: &Running,
    method: Method,
    path: &str,
    body: Option<Value>,
) -> (u16, Value) {
    call(running, method, path, OWNER, body, true).await
}

/// Alice's node with carol as a guest, and dave's seat, his link, and a redeem by his browser.
pub async fn with_a_waiting_claim() -> Running {
    let (alice, _) = with_guest().await;
    let seat = Seat::new(id("dave"), "Dave (finance)").with_relays(vec![id("alice")]);
    seats::add_seat(&alice.node, &id("acme"), seat).unwrap();
    let invite = claims::seat_invite(&alice.node, &id("acme"), id("dave"), DAVE).unwrap();
    let code = invite.link.split("code=").nth(1).unwrap().to_owned();
    claims::redeem(
        &alice.node,
        &ClaimInput::signed(&code, &phone(), "Firefox on Windows"),
        DAVE,
    )
    .await
    .unwrap();
    alice
}

pub fn version(alice: &Running) -> u64 {
    alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
        .version
}

/// Only the invitation status read conceals an existing seat behind the same answer as an absent one.
pub fn refused_status(method: &str, pattern: &str) -> u16 {
    if method == "GET" && pattern == "/api/orgs/{org}/seats/{seat}/claim-link-status" {
        404
    } else {
        403
    }
}
