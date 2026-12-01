//! The desktop app's sign-in through a loopback callback (docs/protocol.md, "App sign-in"; RFC 8252). The
//! handoff asked with `via=loopback` answers with a page that shows the port the desktop app waits on and makes
//! no code. Only when the owner confirms on that page does the browser post the same handoff back, from the
//! node's own origin, and only that post makes the code and answers with the redirect to
//! `http://127.0.0.1:<port>/callback`.
use crate::client_api::{header_text, is_owner, refuse, Admitted, Shared};
use crate::handoff::{
    enabled, hand_over, handoff_of, refusal_of, Via, ACCESS_HEADER, BAD_QUERY, HANDOFF_PATH,
};
use agency_core::config::AccessConfig;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Extension;

/// The page's own policy: nothing to load, no frame, and a form that may post only to the node, whose answer
/// may then go only to a loopback port (Chromium applies `form-action` to the redirect that follows a post;
/// `web/e2e-browsers` shows it).
const PAGE_POLICY: &str = "default-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'self' http://127.0.0.1:*";
/// The page's referrer policy. A browser serializes the `Origin` of a post from a page with `no-referrer` as `null`
/// (Fetch, "serializing a request origin"), which the guard would refuse; `same-origin` keeps the origin for the
/// post to the node and sends no referrer across origins, so nothing of the page reaches the loopback listener.
const PAGE_REFERRER_POLICY: &str = "same-origin";
/// The only body type the page's form sends.
const FORM_TYPE: &str = "application/x-www-form-urlencoded";
/// Why a confirmation that is not a loopback handoff is refused: the other ways in need no page.
const NOT_LOOPBACK: &str = "only the desktop app's sign-in is confirmed on a page";

/// The page on which the owner confirms the desktop app's sign-in. It names the port, which the desktop app shows
/// while it waits, so that the owner sees which app the session goes to before it goes. `state` and `challenge`
/// are 43 base64url characters and `port` a number, so nothing on it needs escaping.
pub(crate) fn page(state: &str, challenge: &str, port: u16) -> Response {
    let body = format!(
        "<!doctype html><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\">\
         <title>Agency</title><h1>Sign in the Agency desktop app?</h1>\
         <p>The desktop app that asked waits on port <strong>{port}</strong>. \
         Continue only if the Agency desktop app on this computer shows the same port.</p>\
         <form method=\"post\" action=\"{HANDOFF_PATH}\">\
         <input type=\"hidden\" name=\"state\" value=\"{state}\">\
         <input type=\"hidden\" name=\"challenge\" value=\"{challenge}\">\
         <input type=\"hidden\" name=\"via\" value=\"loopback\">\
         <input type=\"hidden\" name=\"port\" value=\"{port}\">\
         <button type=\"submit\">Sign in the desktop app</button></form>\
         <p>If you did not start a sign-in in the desktop app, close this page.</p>"
    );
    let mut response = (StatusCode::OK, body).into_response();
    let headers = response.headers_mut();
    for (name, value) in [
        (header::CONTENT_TYPE, "text/html; charset=utf-8"),
        (header::CONTENT_SECURITY_POLICY, PAGE_POLICY),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, PAGE_REFERRER_POLICY),
        (header::CACHE_CONTROL, "no-store"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    response
}

/// Whether a post to the handoff is the page's own form: from the node's public origin, said by the browser
/// (`Origin` and `Sec-Fetch-Site`, which a page cannot set), with the form's body type. The guard asks this in
/// place of the write token, which a form cannot send.
pub(crate) fn is_from_the_page(config: &AccessConfig, headers: &HeaderMap) -> bool {
    let origin = format!("https://{}", config.public_host);
    let is_form = header_text(headers, header::CONTENT_TYPE.as_str())
        .is_some_and(|value| value.split(';').next().map(str::trim) == Some(FORM_TYPE));
    header_text(headers, header::ORIGIN.as_str()) == Some(origin.as_str())
        && header_text(headers, "sec-fetch-site") == Some("same-origin")
        && is_form
}

/// The owner's confirmation from the page: the same handoff, posted. The guard let it in only from the node's own
/// page (`is_from_the_page`, in place of the write token). It makes the code and answers with the redirect to the
/// loopback callback; it takes no other way in.
pub(crate) async fn confirm(
    State(api): Shared,
    Extension(admitted): Extension<Admitted>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(config) = enabled(&api) else {
        return refuse(StatusCode::NOT_FOUND, "no such route");
    };
    let Admitted::Access(identity) = admitted else {
        return refuse(
            StatusCode::FORBIDDEN,
            "the handoff needs a sign-in through Cloudflare Access",
        );
    };
    if !is_owner(&api, &identity) {
        return refuse(StatusCode::FORBIDDEN, "only the node's owner may sign in");
    }
    let Some(handoff) = std::str::from_utf8(&body).ok().and_then(handoff_of) else {
        return refuse(StatusCode::BAD_REQUEST, BAD_QUERY);
    };
    let (_, _, via) = handoff;
    if !matches!(via, Via::Loopback(_)) {
        return refuse(StatusCode::BAD_REQUEST, NOT_LOOPBACK);
    }
    if let Some(refusal) = refusal_of(config, via) {
        return refuse(StatusCode::BAD_REQUEST, refusal);
    }
    let Some(token) = header_text(&headers, ACCESS_HEADER) else {
        return refuse(StatusCode::FORBIDDEN, "no Access token");
    };
    hand_over(&api, config, token, handoff)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handoff::{callback_of, redirect};
    use serde_json::{json, Map, Value};

    const STATE: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
    const CHALLENGE: &str = "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB";
    const CODE: &str = "CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC";
    const PORT: u16 = 54321;

    /// A response as the browser test needs it, with the values above turned into `{state}`, `{challenge}`,
    /// `{code}` and `{port}`.
    async fn described(response: Response) -> Value {
        let template = |text: &str| {
            text.replace(STATE, "{state}")
                .replace(CHALLENGE, "{challenge}")
                .replace(CODE, "{code}")
                .replace(&PORT.to_string(), "{port}")
        };
        let headers: Map<String, Value> = response
            .headers()
            .iter()
            .map(|(name, value)| (name.to_string(), json!(template(value.to_str().unwrap()))))
            .collect();
        let status = response.status().as_u16();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        json!({ "status": status, "headers": headers, "body": template(std::str::from_utf8(&body).unwrap()) })
    }

    /// The page, the post its form makes and the node's answer to it, for the browser test in
    /// `web/e2e-browsers`, which serves them as the node does. `AGENCY_WRITE_FIXTURES=1` writes the file.
    #[tokio::test]
    async fn the_browser_test_serves_what_the_node_answers() {
        let config = AccessConfig::new(
            "agency.example.com",
            "acme.cloudflareaccess.com",
            "a",
            "alice@example.com",
        );
        let form = format!("state={STATE}&challenge={CHALLENGE}&via=loopback&port={PORT}");
        assert_eq!(
            handoff_of(&form),
            Some((STATE, CHALLENGE, Via::Loopback(PORT)))
        );
        let location = callback_of(&config, Via::Loopback(PORT), CODE, STATE);
        let fixture = json!({
            "page": described(page(STATE, CHALLENGE, PORT)).await,
            "form": "state={state}&challenge={challenge}&via=loopback&port={port}",
            "redirect": described(redirect(&location)).await,
        });
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/loopback-sign-in.json"
        );
        let written = format!("{}\n", serde_json::to_string_pretty(&fixture).unwrap());
        if std::env::var("AGENCY_WRITE_FIXTURES").is_ok_and(|value| value == "1") {
            std::fs::write(path, &written).unwrap();
            return;
        }
        assert!(
            std::fs::read_to_string(path).is_ok_and(|kept| kept == written),
            "testdata/loopback-sign-in.json is out of date; run AGENCY_WRITE_FIXTURES=1 cargo test -p agency-adapters --lib loopback and commit the file"
        );
    }
}
