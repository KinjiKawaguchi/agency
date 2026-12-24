//! A person who opens a claim link signed in with another address than the link's is refused, and may not read
//! `GET /api/about` either: the refusal of the claim route itself says where to sign out (`ClaimRefused.signOut`), the
//! place About gives, for the claim page to offer before the person signs in again. Behind Access and behind an
//! OpenID Connect gateway, as the person on the wrong address, through the node's real admission.
//! A request that holds no sign-in learns nothing of it.
mod common;

use agency_proto::claim::ClaimInput;
use agency_core::{claims, seats};
use agency_proto::seat::Seat;
use agency_proto::AccountKey;
use common::access::{access_token, behind_access_with_runtime, PUBLIC_HOST};
use common::oidc_issuer::{behind_oidc, token, Issuer, AUDIENCE};
use common::{id, Running, TOKEN};
use reqwest::Method;
use serde_json::Value;

const CAROL: &str = "carol@example.com";
const GATEWAY_SIGN_OUT: &str = "/oauth2/sign_out?rd=https%3A%2F%2Flogin.example.com%2Flogout";

/// carol's seat in alice's org acme, a link for carol's address, and its code.
fn link_for_carol(running: &Running) -> String {
    let seat = Seat::new(id("carol"), "Carol (finance)").with_relays(vec![id("alice")]);
    seats::add_seat(&running.node, &id("acme"), seat).unwrap();
    let invite = claims::seat_invite(&running.node, &id("acme"), id("carol"), CAROL).unwrap();
    invite.link.split("code=").nth(1).unwrap().to_owned()
}

fn redeem_body(code: &str) -> Value {
    let key = AccountKey::from_seed([0x71; 32]);
    serde_json::to_value(ClaimInput::signed(code, &key, "Firefox on Windows")).unwrap()
}

/// A request at the public host with the sign-in header the node is set up with, the write token, and `body`.
async fn call(
    running: &Running,
    method: Method,
    path: &str,
    sign_in: (&str, String),
    body: Option<Value>,
) -> (u16, Value) {
    let mut request = reqwest::Client::new()
        .request(method, format!("{}{path}", running.url()))
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1")
        .header(sign_in.0, sign_in.1)
        .header("x-agency-token", TOKEN);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

fn access(email: &str) -> (&'static str, String) {
    ("cf-access-jwt-assertion", access_token(email, |_| {}))
}

#[tokio::test]
async fn behind_access_each_refusal_of_the_claim_route_says_where_to_sign_out() {
    let (alice, _) = behind_access_with_runtime(Some("ABCDE12345.dev.example.agency")).await;
    let code = link_for_carol(&alice);
    seats::add_seat(
        &alice.node,
        &id("acme"),
        Seat::new(id("dan"), "Dan (legal)").with_relays(vec![id("alice")]),
    )
    .unwrap();
    claims::seat_invite(&alice.node, &id("acme"), id("dan"), "dan@example.com").unwrap();

    // dan has a link of his own and opens carol's: the claim route refuses the other address.
    let (status, answer) = call(
        &alice,
        Method::POST,
        "/api/claim",
        access("dan@example.com"),
        Some(redeem_body(&code)),
    )
    .await;
    assert_eq!(status, 403, "{answer}");
    assert_eq!(answer["signOut"], "/cdn-cgi/access/logout", "{answer}");
    assert_eq!(
        answer["error"], "that link was made for another address",
        "the route's own words are kept: {answer}"
    );

    // mallory has no link at all: the guard refuses the sign-in, on both claim routes, before any route runs.
    let (status, about) = call(
        &alice,
        Method::GET,
        "/api/about",
        access("mallory@example.com"),
        None,
    )
    .await;
    assert_eq!(status, 403, "the person refused cannot read About: {about}");
    let (status, answer) = call(
        &alice,
        Method::POST,
        "/api/claim",
        access("mallory@example.com"),
        Some(redeem_body(&code)),
    )
    .await;
    assert_eq!(status, 403, "{answer}");
    assert_eq!(answer["signOut"], "/cdn-cgi/access/logout", "{answer}");
    let (status, answer) = call(
        &alice,
        Method::GET,
        "/api/claim",
        access("mallory@example.com"),
        None,
    )
    .await;
    assert_eq!(status, 403, "{answer}");
    assert_eq!(answer["signOut"], "/cdn-cgi/access/logout", "{answer}");
    assert_eq!(
        answer["error"], about["error"],
        "the guard's own words are kept"
    );
    assert!(!answer.to_string().contains("mallory"), "{answer}");

    // No other route's refusal carries it.
    assert!(about.get("signOut").is_none(), "{about}");
    let (status, me) = call(
        &alice,
        Method::GET,
        "/api/me",
        access("mallory@example.com"),
        None,
    )
    .await;
    assert_eq!(status, 403, "{me}");
    assert!(me.get("signOut").is_none(), "{me}");

    assert_eq!(
        call(
            &alice,
            Method::POST,
            "/api/claim",
            access(CAROL),
            Some(redeem_body(&code))
        )
        .await
        .0,
        200,
        "the link still works for carol"
    );
}

fn bearer(issuer: &Issuer, sub: &str, email: &str) -> (&'static str, String) {
    let signed = token(&issuer.issuer(), AUDIENCE, sub, Some(email), "k1", |_| {});
    ("authorization", format!("Bearer {signed}"))
}

#[tokio::test]
async fn behind_a_gateway_the_refusal_gives_the_gateways_sign_out_or_none() {
    let issuer = Issuer::start().await;
    let (alice, _) = behind_oidc(&issuer, |setting| {
        setting.with_sign_out_url(GATEWAY_SIGN_OUT)
    })
    .await;
    let code = link_for_carol(&alice);
    let (status, answer) = call(
        &alice,
        Method::POST,
        "/api/claim",
        bearer(&issuer, "sub-mallory", "mallory@example.com"),
        Some(redeem_body(&code)),
    )
    .await;
    assert_eq!(status, 403, "{answer}");
    assert_eq!(answer["signOut"], GATEWAY_SIGN_OUT, "{answer}");

    // Without `signOutUrl` the node has no sign-out: the provider's own would leave the gateway's session.
    let issuer = Issuer::start().await;
    let (bare, _) = behind_oidc(&issuer, |setting| setting).await;
    let code = link_for_carol(&bare);
    let (status, answer) = call(
        &bare,
        Method::POST,
        "/api/claim",
        bearer(&issuer, "sub-mallory", "mallory@example.com"),
        Some(redeem_body(&code)),
    )
    .await;
    assert_eq!(status, 403, "{answer}");
    assert!(answer.get("signOut").is_none(), "{answer}");
    assert!(answer["error"].is_string(), "{answer}");
}

/// The status and body of `method /api/claim` at the public host with no sign-in at all.
async fn without_sign_in(running: &Running, method: Method) -> (u16, Value) {
    let response = reqwest::Client::new()
        .request(method, format!("{}/api/claim", running.url()))
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1")
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

/// A request that holds no sign-in is refused before anyone is known, and learns no sign-out place: the place
/// reaches only a person the provider vouched for (AgencyRed's case on #1926).
#[tokio::test]
async fn a_request_with_no_sign_in_learns_no_sign_out_place() {
    let issuer = Issuer::start().await;
    let (alice, _) = behind_oidc(&issuer, |setting| {
        setting.with_sign_out_url(GATEWAY_SIGN_OUT)
    })
    .await;
    for method in [Method::GET, Method::POST] {
        let (status, answer) = without_sign_in(&alice, method.clone()).await;
        assert!(status == 401 || status == 403, "{method} {status} {answer}");
        assert!(answer.get("signOut").is_none(), "{method}: {answer}");
    }

    let (alice, _) = behind_access_with_runtime(Some("ABCDE12345.dev.example.agency")).await;
    for method in [Method::GET, Method::POST] {
        let (status, answer) = without_sign_in(&alice, method.clone()).await;
        assert!(status == 401 || status == 403, "{method} {status} {answer}");
        assert!(answer.get("signOut").is_none(), "{method}: {answer}");
    }
}
