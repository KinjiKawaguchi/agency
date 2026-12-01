//! What the tests of the app sign-in share: the handoff as Cloudflare passes it, the app's verifier and
//! challenge, and the redeem as the app makes it.
#![allow(dead_code)]

use super::access::{access_token, PUBLIC_HOST};
use super::Running;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use reqwest::header::HeaderMap;
use reqwest::{redirect, Client, RequestBuilder, StatusCode};
use serde_json::json;
use sha2::{Digest, Sha256};

pub const APP_ID: &str = "ABCDE12345.com.example.agency";
pub const STATE: &str = "Zm9vYmFyLWJhei1xdXV4LTAxMjM0NTY3ODlhYmNkZWZ";
/// What the app keeps: 256 random bits; the node is given only their SHA-256.
pub const VERIFIER: &str = "dmVyaWZpZXItb25seS10aGUtYXBwLWtub3dzLTAxMjM";
pub const OTHER_VERIFIER: &str = "b3RoZXItdmVyaWZpZXItbm90LXRoZS1hcHBzLTAxMjM";
pub const ASSOCIATION: &str = "/.well-known/apple-app-site-association";

/// A request that does not follow redirects.
pub fn request(running: &Running, path: &str) -> RequestBuilder {
    let client = Client::builder()
        .redirect(redirect::Policy::none())
        .build()
        .unwrap();
    client.get(format!("{}{path}", running.url()))
}

/// The handoff through Cloudflare, signed in as `email`.
pub fn handoff(running: &Running, query: &str, email: &str) -> RequestBuilder {
    request(running, &format!("/app/handoff?{query}"))
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1")
        .header("cf-access-jwt-assertion", access_token(email, |_| {}))
}

pub fn challenge_of(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// The handoff query the app sends for `verifier`.
pub fn query(verifier: &str, via: &str) -> String {
    format!(
        "state={STATE}&challenge={}&via={via}",
        challenge_of(verifier)
    )
}

/// The code in the fragment of a handoff's `Location`.
pub fn code_of(location: &str) -> String {
    let fragment = location.split_once('#').unwrap().1;
    let code = fragment.strip_prefix("code=").unwrap();
    code.split_once('&').unwrap().0.to_owned()
}

/// Signs `alice` in through the handoff and returns the code.
pub async fn code(running: &Running, verifier: &str, via: &str) -> String {
    let response = handoff(running, &query(verifier, via), "alice@example.com")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    code_of(header(response.headers(), "location").unwrap())
}

/// A redeem as the app makes it: no Access sign-in, no write token; `client` is who Cloudflare says it is.
pub fn redeem(running: &Running, code: &str, verifier: &str, client: &str) -> RequestBuilder {
    Client::new()
        .post(format!("{}/app/redeem", running.url()))
        .header("cf-connecting-ip", client)
        .json(&json!({ "code": code, "verifier": verifier }))
}

pub fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

pub async fn status(builder: RequestBuilder) -> StatusCode {
    builder.send().await.unwrap().status()
}

/// The node's public origin, which a browser says on a post from its pages.
pub const ORIGIN: &str = "https://agency.example.com";

/// The desktop app's handoff query (and its confirmation's body) for `verifier` and `port`.
pub fn loopback(verifier: &str, port: &str) -> String {
    format!("{}&port={port}", query(verifier, "loopback"))
}

/// What a browser says of a post: its `Origin`, its `Sec-Fetch-Site` and the body's type; `None` leaves one out.
pub struct Said<'a> {
    pub origin: Option<&'a str>,
    pub site: Option<&'a str>,
    pub kind: Option<&'a str>,
}

/// What a browser says when the page's form is posted from the node's own page.
pub const FROM_THE_PAGE: Said = Said {
    origin: Some(ORIGIN),
    site: Some("same-origin"),
    kind: Some("application/x-www-form-urlencoded"),
};

/// A post to the handoff through Cloudflare, signed in as `email`, with what `said` says.
pub fn post(running: &Running, body: &str, email: &str, said: &Said) -> RequestBuilder {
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
pub fn confirm(running: &Running, body: &str, email: &str) -> RequestBuilder {
    post(running, body, email, &FROM_THE_PAGE)
}
