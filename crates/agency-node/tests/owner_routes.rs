//! The routes only the node's owner reaches refuse everyone else the node lets in: a guest (a member it hosts) and a
//! claimant (a person with a claim link), a read and a write alike. The list is the Client API's own declarations,
//! so a route marked owner-only later is held to it without a line here.
mod common;

use agency_core::{claims, seats};
use agency_proto::seat::Seat;
use common::access::{access_token, PUBLIC_HOST};
use common::guests::{with_guest, CAROL};
use common::{id, Running, TOKEN};
use reqwest::Method;
use serde_json::json;

const OWNER: &str = "alice@example.com";
const DAVE: &str = "dave@example.com";

/// A path of the route table with its parameters filled in.
fn filled(pattern: &str) -> String {
    pattern.replace("{org}", "acme")
}

async fn status_of(running: &Running, method: &str, path: &str, email: &str) -> u16 {
    let method = Method::from_bytes(method.as_bytes()).unwrap();
    let mut request = reqwest::Client::new()
        .request(method.clone(), format!("{}{path}", running.url()))
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1")
        .header("cf-access-jwt-assertion", access_token(email, |_| {}))
        .header("x-agency-token", TOKEN);
    if method != Method::GET {
        request = request.json(&json!({}));
    }
    request.send().await.unwrap().status().as_u16()
}

/// Alice's node with carol as a guest and dave as a claimant: a seat for dave and a claim link for his address.
async fn with_guest_and_claimant() -> Running {
    let (alice, _) = with_guest().await;
    let seat = Seat {
        id: id("dave"),
        label: "Dave".into(),
        department: None,
        unit: None,
        ask_about: vec![],
        relays: vec![id("alice")],
    };
    seats::add_seat(&alice.node, &id("acme"), seat).unwrap();
    claims::seat_invite(&alice.node, &id("acme"), id("dave"), DAVE).unwrap();
    alice
}

#[tokio::test]
async fn every_owner_route_refuses_a_guest_and_a_claimant_and_lets_the_owner_in() {
    let alice = with_guest_and_claimant().await;
    let routes = agency_adapters::client_api::owner_routes();
    assert!(routes.len() >= 8, "{routes:?}");
    for (method, pattern) in routes {
        let path = filled(pattern);
        for email in [CAROL, DAVE] {
            assert_eq!(
                status_of(&alice, method, &path, email).await,
                403,
                "{email}: {method} {path}"
            );
        }
        if method == "GET" {
            assert_ne!(
                status_of(&alice, method, &path, OWNER).await,
                403,
                "the owner: {method} {path}"
            );
        }
    }
}
