//! The address a redeem is compared with is the one Access verified (its issuer, audience, expiry and key), never one
//! a request states itself, and a request a proxy forwarded to the node's loopback redeems nothing. Each refusal
//! leaves the link unspent: the right person redeems it afterwards.
mod common;

use agency_core::{claims, seats};
use agency_proto::seat::Seat;
use agency_proto::AccountKey;
use common::access::{access_token, access_token_with_header, behind_access, PUBLIC_HOST};
use common::{alice, id, Running, TOKEN};
use reqwest::RequestBuilder;
use serde_json::{json, Value};

const CAROL: &str = "carol@example.com";
const OWNER: &str = "alice@example.com";

fn phone() -> AccountKey {
    AccountKey::from_seed([0x71; 32])
}

/// Carol's seat on `running` and a link for her address; the link's code.
fn link_for_carol(running: &Running) -> String {
    let seat = Seat::new(id("carol"), "Carol (finance)").with_relays(vec![id("alice")]);
    seats::add_seat(&running.node, &id("acme"), seat).unwrap();
    let invite = claims::seat_invite(&running.node, &id("acme"), id("carol"), CAROL).unwrap();
    invite.link.split("code=").nth(1).unwrap().to_owned()
}

/// A redeem of `code` with the write token, sent to the node's loopback; the caller adds the rest.
fn redeem(running: &Running, code: &str) -> RequestBuilder {
    reqwest::Client::new()
        .post(format!("{}/api/claim", running.url()))
        .header("x-agency-token", TOKEN)
        .json(&json!({ "code": code, "publicKey": phone().public().encoded(), "label": "Firefox on Windows" }))
}

/// `redeem` as it comes through the tunnel with `headers`.
async fn through_tunnel(running: &Running, code: &str, headers: &[(&str, String)]) -> (u16, Value) {
    let mut request = redeem(running, code)
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1");
    for (name, value) in headers {
        request = request.header(*name, value);
    }
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

fn jwt(token: String) -> (&'static str, String) {
    ("cf-access-jwt-assertion", token)
}

/// `signed` with its claims swapped for those of `other`: the key id and the signature stay `signed`'s, so only a
/// check of the signature itself refuses it.
fn with_body_of(signed: String, other: &str) -> String {
    let parts: Vec<&str> = signed.split('.').collect();
    let body = other.split('.').nth(1).unwrap();
    assert_ne!(parts[1], body, "the claims differ");
    format!("{}.{body}.{}", parts[0], parts[2])
}

fn stated_email() -> (&'static str, String) {
    ("cf-access-authenticated-user-email", CAROL.to_owned())
}

#[tokio::test]
async fn an_address_access_did_not_verify_redeems_nothing_and_spends_nothing() {
    let running = behind_access(None).await;
    let code = link_for_carol(&running);
    let cases: Vec<(&str, Vec<(&str, String)>)> = vec![
        ("only the address header", vec![stated_email()]),
        (
            "another audience",
            vec![jwt(access_token(CAROL, |claims| {
                claims["aud"] = json!(["b".repeat(64)])
            }))],
        ),
        (
            "another issuer",
            vec![jwt(access_token(CAROL, |claims| {
                claims["iss"] = json!("https://other.cloudflareaccess.com")
            }))],
        ),
        (
            "expired",
            vec![jwt(access_token(CAROL, |claims| {
                claims["exp"] = json!(claims["nbf"].as_i64().unwrap() - 1)
            }))],
        ),
        (
            "naming a key id Access does not publish",
            vec![jwt(access_token_with_header(
                CAROL,
                |_| {},
                |header| header.kid = Some("k2".into()),
            ))],
        ),
        (
            "carol's claims under the signature of another address's token",
            vec![jwt(with_body_of(
                access_token("dave@example.com", |_| {}),
                &access_token(CAROL, |_| {}),
            ))],
        ),
    ];
    for (case, headers) in cases {
        let (status, answer) = through_tunnel(&running, &code, &headers).await;
        assert!(status == 401 || status == 403, "{case}: {status} {answer}");
        assert!(answer.get("pairingCode").is_none(), "{case}: {answer}");
    }

    let as_owner = [jwt(access_token(OWNER, |_| {})), stated_email()];
    let (status, answer) = through_tunnel(&running, &code, &as_owner).await;
    assert_eq!(
        status, 404,
        "the verified address is the owner's, whatever the header says, and the owner has no claim: {answer}"
    );

    let (status, answer) =
        through_tunnel(&running, &code, &[jwt(access_token(CAROL, |_| {}))]).await;
    assert_eq!(status, 200, "the link was not spent: {answer}");
    assert_eq!(
        answer["pairingCode"],
        json!(phone().public().pairing_code())
    );
}

#[tokio::test]
async fn a_redeem_a_proxy_forwarded_to_a_local_nodes_loopback_is_refused_and_spends_nothing() {
    let (running, _) = alice().await;
    let code = link_for_carol(&running);
    for name in ["forwarded", "x-forwarded-for", "x-real-ip", "via"] {
        let response = redeem(&running, &code)
            .header(name, "for=192.0.2.1")
            .header("cf-access-authenticated-user-email", CAROL)
            .send()
            .await
            .unwrap();
        let status = response.status().as_u16();
        let answer: Value = response.json().await.unwrap_or(Value::Null);
        assert_eq!(status, 403, "{name}: {answer}");
        assert!(answer.get("pairingCode").is_none(), "{name}: {answer}");
    }
    let digest = agency_proto::invite::code_digest(&code);
    let record = running.node.store().load_claim(&digest).unwrap().unwrap();
    assert!(
        matches!(record.state, claims::ClaimState::Open),
        "the link is still open: {:?}",
        record.state
    );
}
