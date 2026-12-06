//! Signing in a native app to Access in a system browser session (docs/protocol.md, "App sign-in"). The app
//! opens `/app/handoff?state=<s>&challenge=<c>&via=<link|scheme>`, or `…&via=loopback&port=<p>` for the desktop
//! app, where passkeys work; Access signs the owner in and the node answers with a redirect to one of three
//! fixed callbacks, with a single-use `code` and the app's `state`: no token. The loopback callback comes only
//! after the owner confirms it on a page of the node (`loopback`). The app then redeems the code with the
//! verifier whose SHA-256 is `challenge` (`POST /app/redeem`), and only then gets the Access JWT. A callback
//! that someone else read is useless without the verifier, which never left the app.
//!
//! Nothing here is logged: the request holds only `state`, `challenge`, `via` and a port, the callback holds a
//! code that is worth nothing alone, and the token appears only in the answer to the redeem.
use crate::app_links::{android_app, app_id};
use crate::attempts::Attempts;
use crate::client_api::{
    header_text, is_owner, is_same_secret, page_response, refuse, Admitted, ClientApi, Shared,
};
use agency_core::config::AccessConfig;
use agency_proto::clock::{Duration, OffsetDateTime};
use axum::body::{Body, Bytes};
use axum::extract::{ConnectInfo, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::Extension;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Mutex;

pub const HANDOFF_PATH: &str = "/app/handoff";
pub const CALLBACK_PATH: &str = "/app/callback";
pub const REDEEM_PATH: &str = "/app/redeem";
/// The scheme of the callback for a host the app has no universal link for. It carries no secret alone.
pub const CALLBACK_SCHEME: &str = "agency-signin";
/// The header Access sends the verified JWT in.
pub(crate) const ACCESS_HEADER: &str = "cf-access-jwt-assertion";
/// 32 random bytes (or a SHA-256) as unpadded base64url: the length of a state, a challenge, a code, and a verifier.
const SECRET_LENGTH: usize = 43;
/// How long a code can be redeemed.
const CODE_LIFETIME_SECONDS: i64 = 60;
/// The most codes waiting to be redeemed: a sign-in is the owner's, so this is generous.
const MOST_PENDING: usize = 64;
/// How many redeems one client address may try in a minute (the table of addresses is `attempts`).
const REDEEMS_PER_MINUTE: usize = 20;
/// Why `via=scheme` is refused: the answer a browser session shows the person who sees it.
const SCHEME_REFUSED: &str = "this node signs the app in only through the universal link of its own host; the custom scheme is off (access.allowSchemeSignIn)";
/// Why `via=loopback` is refused, said so that the desktop app can tell a node that has it off from a release
/// that does not know it (whose answer is the `BAD_QUERY` of its release).
pub(crate) const LOOPBACK_REFUSED: &str =
    "this node does not sign the desktop app in; the loopback callback is off (access.allowLoopbackSignIn)";
/// Why `via=link` is refused on a node that names no app the link on its host could open.
const LINK_REFUSED: &str =
    "this node names no app for the link on its host (access.appId, access.androidApp)";
/// Why `via=scheme` is refused on a node that names no Apple app: the scheme is that app's way in, whatever
/// `allowSchemeSignIn` says.
const SCHEME_NEEDS_APPLE_APP: &str =
    "the custom scheme is the Apple app's way in, and this node names no Apple app (access.appId)";
/// Why the state-only form is refused on a node that names no Apple app, the only one that sent it.
const LEGACY_REFUSED: &str = "this node names no Apple app (access.appId)";
pub(crate) const BAD_QUERY: &str = "the query must be state, challenge (43 base64url characters each) and via (link, scheme, or loopback and a port from 1024 to 65535)";
/// The loopback callback's host: the IPv4 loopback address, never a name such as `localhost` (RFC 8252, 8.3).
const LOOPBACK_HOST: &str = "127.0.0.1";
/// The lowest port a loopback callback may name, and the digits a port has between it and 65535.
const LOWEST_LOOPBACK_PORT: u16 = 1024;
const PORT_DIGITS: std::ops::RangeInclusive<usize> = 4..=5;
const CALLBACK_PAGE: &str =
    "<!doctype html><meta charset=\"utf-8\"><title>Agency</title><p>Return to the Agency app.</p>";

/// The access setting, when it names at least one way in: an Apple app, an Android app, or the desktop app's
/// loopback callback. Without one there is no handoff and no redeem.
pub(crate) fn enabled(api: &ClientApi) -> Option<&AccessConfig> {
    let config = api.access.as_ref()?.provider().access_config()?;
    let is_on =
        app_id(config).is_some() || android_app(config).is_some() || config.allow_loopback_sign_in;
    is_on.then_some(config)
}

fn is_secret(text: &str) -> bool {
    text.len() == SECRET_LENGTH
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Where the callback goes: the App Link or universal link on the node's own host, the Apple app's custom
/// scheme, or the desktop app's listener on a loopback port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Via {
    Link,
    Scheme,
    Loopback(u16),
}

/// A loopback port as the request writes it: 4 or 5 ASCII digits, the first not `0`, from 1024 to 65535. Every
/// byte is checked before the number is read, since reading a `u16` also takes a leading `+`.
fn port_of(text: &str) -> Option<u16> {
    let is_digits = PORT_DIGITS.contains(&text.len())
        && !text.starts_with('0')
        && text.bytes().all(|b| b.is_ascii_digit());
    let port = is_digits.then(|| text.parse::<u16>().ok()).flatten()?;
    (port >= LOWEST_LOOPBACK_PORT).then_some(port)
}

/// A handoff as the query, or the confirmation page's form, writes it: exactly
/// `state=<43>&challenge=<43>&via=link|scheme`, or `…&via=loopback&port=<p>`, in that order. The alphabet leaves
/// no room for another parameter or an escape, and nothing of it chooses where the answer goes but the three
/// fixed callbacks and, for the loopback one, its port.
pub(crate) fn handoff_of(text: &str) -> Option<(&str, &str, Via)> {
    let mut parts = text.split('&');
    let state = parts.next()?.strip_prefix("state=")?;
    let challenge = parts.next()?.strip_prefix("challenge=")?;
    let via = match parts.next()?.strip_prefix("via=")? {
        "link" => Via::Link,
        "scheme" => Via::Scheme,
        "loopback" => Via::Loopback(port_of(parts.next()?.strip_prefix("port=")?)?),
        _ => return None,
    };
    let is_exact = parts.next().is_none() && is_secret(state) && is_secret(challenge);
    is_exact.then_some((state, challenge, via))
}

/// Why the node does not take this way in, when it does not: the link needs an app it can open, the scheme is
/// the Apple app's and needs `allowSchemeSignIn` as well, and the loopback callback needs
/// `allowLoopbackSignIn`.
pub(crate) fn refusal_of(config: &AccessConfig, via: Via) -> Option<&'static str> {
    match via {
        Via::Link => {
            let has_app = app_id(config).is_some() || android_app(config).is_some();
            (!has_app).then_some(LINK_REFUSED)
        }
        Via::Scheme if app_id(config).is_none() => Some(SCHEME_NEEDS_APPLE_APP),
        Via::Scheme => (!config.allow_scheme_sign_in).then_some(SCHEME_REFUSED),
        Via::Loopback(_) => (!config.allow_loopback_sign_in).then_some(LOOPBACK_REFUSED),
    }
}

/// Where the callback with `code` goes. It is built only from the configured public host, the fixed scheme, or
/// the loopback address and the port as a number. The code is in the fragment, except for the loopback
/// listener, to which a browser never sends a fragment (RFC 8252, 7.3).
pub(crate) fn callback_of(config: &AccessConfig, via: Via, code: &str, state: &str) -> String {
    match via {
        Via::Link => format!(
            "https://{}{CALLBACK_PATH}#code={code}&state={state}",
            config.public_host
        ),
        Via::Scheme => format!("{CALLBACK_SCHEME}://callback#code={code}&state={state}"),
        Via::Loopback(port) => {
            format!("http://{LOOPBACK_HOST}:{port}/callback?code={code}&state={state}")
        }
    }
}

/// Makes a code for the owner's Access token and answers with the redirect to the callback of `via`.
pub(crate) fn hand_over(
    api: &ClientApi,
    config: &AccessConfig,
    token: &str,
    (state, challenge, via): (&str, &str, Via),
) -> Response {
    let Some(code) = api.handoff.mint(api.node.now(), token, challenge) else {
        return refuse(
            StatusCode::SERVICE_UNAVAILABLE,
            "too many sign-ins are waiting",
        );
    };
    redirect(&callback_of(config, via, &code, state))
}

pub(crate) fn redirect(location: &str) -> Response {
    let Ok(location) = HeaderValue::from_str(location) else {
        return refuse(
            StatusCode::INTERNAL_SERVER_ERROR,
            "cannot hand the session over",
        );
    };
    let mut response = StatusCode::SEE_OTHER.into_response();
    let headers = response.headers_mut();
    headers.insert(header::LOCATION, location);
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    response
}

/// The form of the handoff before the code exchange: the query is exactly `state=<43>`. It is answered as
/// before, with the token in the fragment, until the apps in use speak the exchange (deprecated, docs/protocol.md).
fn legacy_state_of(uri: &Uri) -> Option<&str> {
    let state = uri.query()?.strip_prefix("state=")?;
    is_secret(state).then_some(state)
}

struct Pending {
    token: String,
    challenge: String,
    expires: OffsetDateTime,
}

#[derive(Default)]
struct Pool {
    pending: HashMap<String, Pending>,
    /// The tries of each client address to redeem, within the minute.
    attempts: Attempts,
}

/// The codes made by `/app/handoff` and waiting to be redeemed, in memory: a restart of the node ends them,
/// which costs the owner one more sign-in.
#[derive(Default)]
pub struct Codes(Mutex<Pool>);

/// What a redeem came to.
enum Redeemed {
    Token(String),
    /// Unknown, used, expired, malformed, or the wrong verifier: one answer for all, so the answer teaches
    /// nothing about which.
    Invalid,
    /// Too many tries from this address; seconds until one more is allowed.
    Limited(i64),
}

impl Codes {
    /// A fresh code for `token`, valid for a minute, bound to `challenge`; `None` when too many wait.
    fn mint(&self, now: OffsetDateTime, token: &str, challenge: &str) -> Option<String> {
        let mut pool = self.0.lock().ok()?;
        pool.pending.retain(|_, one| one.expires > now);
        if pool.pending.len() >= MOST_PENDING {
            return None;
        }
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).expect("the operating system gives random bytes");
        let code = URL_SAFE_NO_PAD.encode(bytes);
        pool.pending.insert(
            code.clone(),
            Pending {
                token: token.to_owned(),
                challenge: challenge.to_owned(),
                expires: now + Duration::seconds(CODE_LIFETIME_SECONDS),
            },
        );
        Some(code)
    }

    /// Redeems `code` with `verifier` for a client address. The code is taken out whatever the verifier says,
    /// so a code is tried once; the token goes only to the one whose verifier hashes to the challenge.
    fn redeem(&self, now: OffsetDateTime, client: &str, code: &str, verifier: &str) -> Redeemed {
        let Ok(mut pool) = self.0.lock() else {
            return Redeemed::Invalid;
        };
        if let Err(wait) = pool.attempts.try_once(now, client, REDEEMS_PER_MINUTE) {
            return Redeemed::Limited(wait);
        }
        pool.pending.retain(|_, one| one.expires > now);
        let (true, true) = (is_secret(code), is_secret(verifier)) else {
            return Redeemed::Invalid;
        };
        let Some(pending) = pool.pending.remove(code) else {
            return Redeemed::Invalid;
        };
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        if is_same_secret(&challenge, &pending.challenge) {
            Redeemed::Token(pending.token)
        } else {
            Redeemed::Invalid
        }
    }
}

/// Redirects the owner's verified Access session to the link or the scheme callback with a single-use code, or,
/// for the loopback callback, shows the page on which the owner confirms it (and makes no code). The request
/// contributes nothing to the target but `state`, the code's challenge, which callback, and the loopback port.
pub(crate) async fn handoff(
    State(api): Shared,
    Extension(admitted): Extension<Admitted>,
    uri: Uri,
    headers: HeaderMap,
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
    let exchange = uri.query().and_then(handoff_of);
    // The two forms exclude each other: the old one is exactly `state=<43>`, which has no `&`.
    let legacy = legacy_state_of(&uri);
    if exchange.is_none() && legacy.is_none() {
        return refuse(StatusCode::BAD_REQUEST, BAD_QUERY);
    }
    let Some(token) = header_text(&headers, ACCESS_HEADER) else {
        return refuse(StatusCode::FORBIDDEN, "no Access token");
    };
    match (exchange, legacy) {
        (Some((state, challenge, via)), _) => {
            if let Some(refusal) = refusal_of(config, via) {
                return refuse(StatusCode::BAD_REQUEST, refusal);
            }
            match via {
                Via::Loopback(port) => crate::loopback::page(state, challenge, port),
                Via::Link | Via::Scheme => hand_over(&api, config, token, (state, challenge, via)),
            }
        }
        (None, Some(state)) => {
            if app_id(config).is_none() {
                return refuse(StatusCode::BAD_REQUEST, LEGACY_REFUSED);
            }
            // Deprecated: the token travels in the fragment of the universal link. Logged in the node's log, with
            // the node's time, so that it can be told when it was last used; the line holds no URL, no token and
            // no state. The request comes from a browser session, which carries no app version.
            (api.log)(
                "the app handoff was used in its deprecated form (state only, no code exchange)",
            );
            if let Err(error) = agency_core::deprecated_handoffs::note(&api.node).await {
                (api.log)(&format!(
                    "the deprecated handoffs could not be counted: {error}"
                ));
            }
            redirect(&format!(
                "https://{}{CALLBACK_PATH}#token={token}&state={state}",
                config.public_host
            ))
        }
        (None, None) => refuse(StatusCode::BAD_REQUEST, "no handoff"),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RedeemInput {
    code: String,
    verifier: String,
}

/// The address a redeem is counted against. The node is reached through a tunnel on this machine, so the peer
/// is the tunnel and Cloudflare says who the client is; a peer that is not on this machine is its own client.
pub(crate) fn client_of(peer: SocketAddr, headers: &HeaderMap) -> String {
    if peer.ip().is_loopback() {
        let named =
            header_text(headers, "cf-connecting-ip").and_then(|ip| ip.parse::<IpAddr>().ok());
        return named.map_or_else(|| "unknown".to_owned(), |ip| ip.to_string());
    }
    peer.ip().to_string()
}

/// Exchanges a code and the verifier for the Access token the handoff made it for. It is not behind Access: the
/// app has no Access session (the token is what it is asking for), and what admits it is the code, which only
/// the browser session that signed the owner in was given, and the verifier, which only the app has. Every
/// way to fail gets the same answer; a code is tried once; each client address gets a few tries a minute.
pub(crate) async fn redeem(
    State(api): Shared,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if enabled(&api).is_none() {
        return refuse(StatusCode::NOT_FOUND, "no such route");
    }
    let client = client_of(peer, &headers);
    let input = serde_json::from_slice::<RedeemInput>(&body).ok();
    let (code, verifier) = input
        .as_ref()
        .map_or(("", ""), |one| (one.code.as_str(), one.verifier.as_str()));
    let mut response = match api.handoff.redeem(api.node.now(), &client, code, verifier) {
        Redeemed::Token(token) => {
            (StatusCode::OK, axum::Json(json!({ "token": token }))).into_response()
        }
        Redeemed::Invalid => refuse(StatusCode::BAD_REQUEST, "the code is not valid"),
        Redeemed::Limited(seconds) => {
            let mut limited = refuse(StatusCode::TOO_MANY_REQUESTS, "too many tries");
            if let Ok(value) = HeaderValue::from_str(&seconds.to_string()) {
                limited.headers_mut().insert(header::RETRY_AFTER, value);
            }
            limited
        }
    };
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// The callback is meant for the app, which takes it before it loads. If a browser loads it anyway, it
/// gets a page with no script that reads nothing from the URL.
pub(crate) async fn callback() -> Response {
    page_response("text/html; charset=utf-8", Body::from(CALLBACK_PAGE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loopback_port_is_read_only_from_four_or_five_plain_digits() {
        for (text, port) in [("1024", 1024), ("8080", 8080), ("65535", 65535)] {
            assert_eq!(port_of(text), Some(port), "{text}");
        }
        for text in [
            "",
            "+8080",
            "08080",
            "0",
            "1023",
            "65536",
            "99999",
            "123",
            "123456",
            "-1",
            " 8080",
            "8080 ",
            "8_080",
            "\u{0668}080",
        ] {
            assert_eq!(port_of(text), None, "{text:?}");
        }
    }

    #[test]
    fn each_code_is_made_from_fresh_random_bytes() {
        let codes = Codes::default();
        let now = OffsetDateTime::UNIX_EPOCH;
        let first = codes.mint(now, "token", "challenge").unwrap();
        let second = codes.mint(now, "token", "challenge").unwrap();
        assert!(is_secret(&first) && is_secret(&second));
        assert_ne!(first, second, "two codes are never the same");
        assert_ne!(
            first,
            URL_SAFE_NO_PAD.encode([0u8; 32]),
            "a code is not all zeros"
        );
    }
}
