//! The desktop app's sign-in through a loopback callback: off unless `access.allowLoopbackSignIn`, a page on which
//! the owner confirms it before any code is made, and a confirmation the guard takes only from that page.
mod common;

use common::access::{access_token, behind_access_with, PUBLIC_HOST};
use common::handoff::*;
use common::Running;
use reqwest::{redirect, Client, RequestBuilder, StatusCode};
use serde_json::{json, Value};

const PORT: u16 = 49152;
const ORIGIN: &str = "https://agency.example.com";

/// alice's node behind Access with the loopback callback on, and nothing else.
async fn loopback_only() -> Running {
    behind_access_with(|access| access.with_loopback_sign_in(true)).await
}

fn loopback(verifier: &str, port: &str) -> String {
    format!("{}&port={port}", query(verifier, "loopback"))
}

/// What a browser says of a post: its `Origin`, its `Sec-Fetch-Site` and the body's type; `None` leaves one out.
struct Said<'a> {
    origin: Option<&'a str>,
    site: Option<&'a str>,
    kind: Option<&'a str>,
}

/// What a browser says when the page's form is posted from the node's own page.
const FROM_THE_PAGE: Said = Said {
    origin: Some(ORIGIN),
    site: Some("same-origin"),
    kind: Some("application/x-www-form-urlencoded"),
};

/// A post to the handoff through Cloudflare, signed in as `email`, with what `said` says.
fn post(running: &Running, body: &str, email: &str, said: &Said) -> RequestBuilder {
    let mut builder = Client::builder()
        .redirect(redirect::Policy::none())
        .build()
        .unwrap()
        .post(format!("{}/app/handoff", running.url()))
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1")
        .header("cf-access-jwt-assertion", access_token(email, |_| {}))
        .body(body.to_owned());
    for (name, value) in [
        ("origin", said.origin),
        ("sec-fetch-site", said.site),
        ("content-type", said.kind),
    ] {
        if let Some(value) = value {
            builder = builder.header(name, value);
        }
    }
    builder
}

/// The page's form posted back, as a browser posts it from the node's own page.
fn confirm(running: &Running, body: &str, email: &str) -> RequestBuilder {
    post(running, body, email, &FROM_THE_PAGE)
}

#[tokio::test]
async fn the_handoff_shows_a_page_that_names_the_port_and_makes_no_code() {
    let running = loopback_only().await;
    let response = handoff(&running, &loopback(VERIFIER, "49152"), "alice@example.com")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let headers = response.headers().clone();
    assert!(header(&headers, "location").is_none(), "no redirect yet");
    assert_eq!(
        header(&headers, "content-type"),
        Some("text/html; charset=utf-8")
    );
    assert_eq!(
        header(&headers, "content-security-policy"),
        Some("default-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'self' http://127.0.0.1:*")
    );
    assert_eq!(header(&headers, "cache-control"), Some("no-store"));
    assert_eq!(header(&headers, "referrer-policy"), Some("no-referrer"));
    let page = response.text().await.unwrap();
    assert!(page.contains("port <strong>49152</strong>"), "{page}");
    assert!(page.contains("<form method=\"post\" action=\"/app/handoff\">"));
    assert!(!page.contains("<script"), "no script");
    assert!(!page.contains("code"), "no code on the page");

    // Every page is a code that was not made: the pool of 64 stays empty.
    for _ in 0..70 {
        let again = handoff(&running, &loopback(VERIFIER, "49152"), "alice@example.com");
        assert_eq!(status(again).await, StatusCode::OK);
    }
    let link = handoff(&running, &query(VERIFIER, "link"), "alice@example.com");
    assert_eq!(
        status(link).await,
        StatusCode::BAD_REQUEST,
        "no app for the link"
    );
}

#[tokio::test]
async fn the_confirmation_redirects_to_the_loopback_port_with_the_code_in_the_query() {
    let running = loopback_only().await;
    let response = confirm(&running, &loopback(VERIFIER, "49152"), "alice@example.com")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    let headers = response.headers();
    let location = header(headers, "location").unwrap();
    let code = location
        .strip_prefix(&format!("http://127.0.0.1:{PORT}/callback?code="))
        .and_then(|rest| rest.strip_suffix(&format!("&state={STATE}")))
        .unwrap_or_else(|| panic!("{location}"));
    assert_eq!(code.len(), 43);
    assert!(
        !location.contains('#'),
        "a browser sends no fragment to the listener"
    );
    assert_eq!(header(headers, "cache-control"), Some("no-store"));
    assert_eq!(header(headers, "referrer-policy"), Some("no-referrer"));

    let redeemed = redeem(&running, code, VERIFIER, "203.0.113.7")
        .send()
        .await
        .unwrap();
    assert_eq!(redeemed.status(), 200);
    let body: Value = redeemed.json().await.unwrap();
    assert_eq!(
        body,
        json!({ "token": access_token("alice@example.com", |_| {}) })
    );
}

#[tokio::test]
async fn the_loopback_callback_is_off_unless_the_owner_turned_it_on() {
    let running = behind_access_with(|access| access.with_app_id(Some(APP_ID.into()))).await;
    let page = handoff(&running, &loopback(VERIFIER, "49152"), "alice@example.com")
        .send()
        .await
        .unwrap();
    assert_eq!(page.status(), StatusCode::BAD_REQUEST);
    assert!(page
        .text()
        .await
        .unwrap()
        .contains("access.allowLoopbackSignIn"));
    let confirmed = confirm(&running, &loopback(VERIFIER, "49152"), "alice@example.com")
        .send()
        .await
        .unwrap();
    assert_eq!(confirmed.status(), StatusCode::BAD_REQUEST);
    assert!(header(confirmed.headers(), "location").is_none());

    let nothing = behind_access_with(|access| access).await;
    let handed = handoff(&nothing, &loopback(VERIFIER, "49152"), "alice@example.com");
    assert_eq!(
        status(handed).await,
        StatusCode::NOT_FOUND,
        "no way in, no route"
    );
}

#[tokio::test]
async fn a_port_is_four_or_five_digits_from_1024_to_65535_and_nothing_else() {
    let running = loopback_only().await;
    for port in ["1024", "65535", "8080"] {
        let page = handoff(&running, &loopback(VERIFIER, port), "alice@example.com");
        assert_eq!(status(page).await, StatusCode::OK, "{port}");
    }
    let bad_ports = [
        "", "+8080", "08080", "1023", "65536", "99999", "123", "123456", "-1", "8080%20", "80 80",
        "%38080", "0x1F90",
    ];
    for port in bad_ports {
        let page = handoff(&running, &loopback(VERIFIER, port), "alice@example.com");
        assert_eq!(status(page).await, StatusCode::BAD_REQUEST, "{port:?}");
        let posted = confirm(&running, &loopback(VERIFIER, port), "alice@example.com");
        assert_eq!(status(posted).await, StatusCode::BAD_REQUEST, "{port:?}");
    }
    for query in [
        format!("{}&port=8080&port=8081", query(VERIFIER, "loopback")),
        query(VERIFIER, "loopback"),
        format!("{}&port=8080", query(VERIFIER, "link")),
        format!("port=8080&{}", query(VERIFIER, "loopback")),
    ] {
        let page = handoff(&running, &query, "alice@example.com");
        assert_eq!(status(page).await, StatusCode::BAD_REQUEST, "{query}");
    }
}

#[tokio::test]
async fn the_confirmation_is_taken_only_from_the_owners_page_on_the_nodes_origin() {
    let running = loopback_only().await;
    let body = loopback(VERIFIER, "49152");
    let with_origin = |origin| Said {
        origin,
        ..FROM_THE_PAGE
    };
    let with_site = |site| Said {
        site,
        ..FROM_THE_PAGE
    };
    let with_kind = |kind| Said {
        kind,
        ..FROM_THE_PAGE
    };
    let refused = [
        ("no origin", with_origin(None)),
        (
            "http origin",
            with_origin(Some("http://agency.example.com")),
        ),
        (
            "other origin",
            with_origin(Some("https://evil.example.com")),
        ),
        (
            "origin with a port",
            with_origin(Some("https://agency.example.com:443")),
        ),
        ("null origin", with_origin(Some("null"))),
        ("no fetch site", with_site(None)),
        ("cross-site", with_site(Some("cross-site"))),
        ("same-site", with_site(Some("same-site"))),
        ("typed", with_site(Some("none"))),
        ("no body type", with_kind(None)),
        ("json", with_kind(Some("application/json"))),
        (
            "multipart",
            with_kind(Some("multipart/form-data; boundary=x")),
        ),
    ];
    let as_alice = refused
        .iter()
        .map(|(why, said)| (*why, post(&running, &body, "alice@example.com", said)));
    let as_mallory = std::iter::once((
        "not the owner",
        confirm(&running, &body, "mallory@example.com"),
    ));
    for (why, builder) in as_alice.chain(as_mallory) {
        let response = builder.send().await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{why}");
        assert!(header(response.headers(), "location").is_none(), "{why}");
    }
    let unsigned = Client::new()
        .post(format!("{}/app/handoff", running.url()))
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1")
        .header("origin", ORIGIN)
        .header("sec-fetch-site", "same-origin")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(body.clone());
    assert_eq!(
        status(unsigned).await,
        StatusCode::FORBIDDEN,
        "no Access sign-in"
    );
    let local = Client::new()
        .post(format!("{}/app/handoff", running.url()))
        .header("origin", ORIGIN)
        .header("sec-fetch-site", "same-origin")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(body);
    assert_eq!(
        status(local).await,
        StatusCode::FORBIDDEN,
        "a local request"
    );
}

#[tokio::test]
async fn only_the_loopback_handoff_is_confirmed_by_a_post() {
    let running = behind_access_with(|access| {
        access
            .with_app_id(Some(APP_ID.into()))
            .with_scheme_sign_in(true)
            .with_loopback_sign_in(true)
    })
    .await;
    for via in ["link", "scheme"] {
        let response = confirm(&running, &query(VERIFIER, via), "alice@example.com")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{via}");
        assert!(header(response.headers(), "location").is_none(), "{via}");
    }
    let state_only = confirm(&running, &format!("state={STATE}"), "alice@example.com");
    assert_eq!(status(state_only).await, StatusCode::BAD_REQUEST);
}
