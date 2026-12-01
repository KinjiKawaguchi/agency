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
/// may then go only to a loopback port (a browser applies `form-action` to the redirect that follows a post).
const PAGE_POLICY: &str = "default-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'self' http://127.0.0.1:*";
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
        (header::REFERRER_POLICY, "no-referrer"),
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
