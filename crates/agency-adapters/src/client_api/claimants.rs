//! What a claimant may reach of the Client API: a person who signed in to Access with the address of a claim
//! link, before they are a guest. The routes declared `for_claimants` (the claim routes) and the web client's
//! own pages, and nothing else: every other route answers 403.
use super::{json_body, refuse, respond, Admitted, ClientApi, Route, Shared};
use crate::attempts::Attempts;
use agency_proto::claim::{ClaimInput, ClaimRefused};
use axum::body::Bytes;
use axum::extract::{ConnectInfo, Extension, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, PoisonError};

const CLAIM: &str = "/api/claim";

pub(super) const ROUTES: &[Route] = &[
    Route::get(CLAIM).for_claimants().reported(),
    Route::post(CLAIM).for_claimants().reported(),
];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new().route(CLAIM, get(get_claim).post(post_claim))
}

/// Whether a claimant may make this request at all. HEAD goes with GET. The web client's pages hold none of
/// the node's data, so the claim page can load; it reads the node only through the claim routes.
pub(super) fn may(method: &Method, path: &str) -> bool {
    let method = if method == Method::HEAD {
        "GET"
    } else {
        method.as_str()
    };
    let is_page = method == "GET" && super::guests::is_the_client(path);
    is_page
        || super::declared()
            .any(|route| route.is_for_claimants() && route.method == method && route.path == path)
}

/// Whether the request is a write a claimant may make: the write half of the table.
pub(super) fn may_write(method: &Method, path: &str) -> bool {
    method != Method::GET && method != Method::HEAD && may(method, path)
}

/// The most bytes of a refusal's body that are read to carry it over: a refusal is `{ "error": <words> }`.
const REFUSAL_BYTES: usize = 4096;

/// The mark of a 403 that follows a sign-in the node verified: the guard's for a sign-in that names nobody it knows,
/// and the redeem's for another address than the link's. A refusal without it (no sign-in, a bad token, a remote
/// address to a local node, a forwarded request) says nothing of where to sign out.
#[derive(Clone, Copy, Debug)]
pub(super) struct AfterSignIn;

/// Wraps the guard: a 403 of the claim routes that carries `AfterSignIn` becomes `ClaimRefused` with the node's
/// sign-out place, the one About gives. The person refused may not read About, and the claim page has no other way
/// to learn where to sign out. No other route and no other refusal is touched.
pub(super) async fn with_sign_out(State(api): Shared, request: Request, next: Next) -> Response {
    let is_claim = request.uri().path() == CLAIM;
    let response = next.run(request).await;
    let is_after_sign_in = response.extensions().get::<AfterSignIn>().is_some();
    // The mark is put only on a 403.
    if !is_claim || !is_after_sign_in {
        return response;
    }
    let bytes = axum::body::to_bytes(response.into_body(), REFUSAL_BYTES)
        .await
        .unwrap_or_default();
    let error = serde_json::from_slice::<serde_json::Value>(&bytes)
        .ok()
        .and_then(|body| body.get("error")?.as_str().map(str::to_owned))
        .unwrap_or_else(|| "refused".to_owned());
    let refused = ClaimRefused {
        error,
        sign_out: agency_core::about::sign_out(&api.node.config()),
    };
    super::json_response(StatusCode::FORBIDDEN, &refused)
}

/// How many redeems of a claim link one client address may try in a minute.
const CLAIM_TRIES_PER_MINUTE: usize = 20;

/// Counts one try of `client` in the table. A lock that a panic left poisoned is taken as it is: the table holds counts
/// only, and a limit that stopped counting would let a code be guessed without limit until the node restarts.
fn count_try(table: &Mutex<Attempts>, now: time::OffsetDateTime, client: &str) -> Result<(), i64> {
    table
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .try_once(now, client, CLAIM_TRIES_PER_MINUTE)
}

/// Where the claim of the person who signed in with the address of a claim link stands.
async fn get_claim(State(api): Shared, Extension(admitted): Extension<Admitted>) -> Response {
    let Admitted::Claimant(email) = &admitted else {
        // The owner and a local request have no claim: there is nothing here, as for an address that redeemed none.
        return refuse(StatusCode::NOT_FOUND, "no claim");
    };
    respond(agency_core::claims::state(&api.node, email))
}

/// A claimant's browser redeems the code of its link with the device key it made. The write token and the JSON body
/// are checked before, as for every write; the authority is the Access sign-in and the code. Each client address gets
/// a few tries a minute, even with a good code, from the table the app's sign-in code has (`attempts`).
async fn post_claim(
    State(api): Shared,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Extension(admitted): Extension<Admitted>,
    headers: HeaderMap,
    bytes: Bytes,
) -> Response {
    let Admitted::Claimant(email) = &admitted else {
        return refuse(StatusCode::NOT_FOUND, "no claim");
    };
    let client = crate::handoff::client_of(peer, &headers);
    let tried = count_try(&api.claim_attempts, api.node.now(), &client);
    if let Err(seconds) = tried {
        let mut limited = refuse(StatusCode::TOO_MANY_REQUESTS, "too many tries");
        if let Ok(value) = HeaderValue::from_str(&seconds.to_string()) {
            limited.headers_mut().insert(header::RETRY_AFTER, value);
        }
        return limited;
    }
    let result = match json_body::<ClaimInput>(&bytes, "claim") {
        Ok(input) => {
            agency_core::claims::redeem(
                &api.node,
                &input.code,
                email,
                &input.public_key,
                &input.label,
            )
            .await
        }
        Err(error) => Err(error),
    };
    // The caller is a claimant, so a 403 here (another address than the link's) follows a verified sign-in.
    let mut response = respond(result);
    if response.status() == StatusCode::FORBIDDEN {
        response.extensions_mut().insert(AfterSignIn);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_a_panic_poisoned_still_counts_the_tries() {
        let table = Mutex::new(Attempts::default());
        let now = time::OffsetDateTime::UNIX_EPOCH;
        let poisoned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _held = table.lock().unwrap();
            panic!("a thread died holding the table");
        }));
        assert!(poisoned.is_err() && table.is_poisoned());
        for tried in 1..=CLAIM_TRIES_PER_MINUTE {
            assert_eq!(count_try(&table, now, "203.0.113.7"), Ok(()), "try {tried}");
        }
        assert!(
            count_try(&table, now, "203.0.113.7").is_err(),
            "the next one is limited"
        );
    }

    #[test]
    fn a_claimant_reaches_the_claim_and_the_pages_and_nothing_else() {
        assert!(may(&Method::GET, "/api/claim"));
        assert!(may_write(&Method::POST, "/api/claim"));
        assert!(may(&Method::GET, "/"));
        assert!(may(&Method::GET, "/claim/continue"));
        for (method, path) in [
            (Method::GET, "/api/me"),
            (Method::GET, "/api/claim/extra"),
            (Method::PUT, "/api/claim"),
            (Method::DELETE, "/api/claim"),
            (Method::POST, "/api/devices/changes"),
            (Method::GET, "/metrics"),
            (Method::GET, "/app/handoff"),
        ] {
            assert!(!may(&method, path), "{method} {path}");
        }
        assert!(!may_write(&Method::GET, "/api/claim"));
    }
}
