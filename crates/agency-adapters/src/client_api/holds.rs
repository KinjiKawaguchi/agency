//! The writes a person makes about their own requests, under `/api/orgs/{org}/teams/{team}/requests/{id}`: `hold`
//! puts off a request that waits for them and takes the hold back (`agency_core::holds`; "Holding a request" in
//! docs/protocol.md), and `seen` records how far they have seen the thread of one they are in talk about
//! (`agency_core::request_talk`; "Requests in talk"). They are the node's owner's, or a guest's for a request of its
//! own. None is declared for local agents, so on a node with a sign-in nothing over loopback reaches them.
use super::{caller_of, json_body, parse_id, respond, Admitted, ClientApi, Route, Shared};
use agency_core::holds::{hold, take_back};
use agency_core::request_talk::mark_seen;
use agency_proto::client_version;
use agency_proto::holds::HoldInput;
use agency_proto::request_talk::SeenInput;
use axum::body::Bytes;
use axum::extract::{Extension, Path};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::post;
use axum::Router;
use std::sync::Arc;

const HOLD: &str = "/api/orgs/{org}/teams/{team}/requests/{id}/hold";
const SEEN: &str = "/api/orgs/{org}/teams/{team}/requests/{id}/seen";

/// The routes below.
pub(super) const ROUTES: &[Route] = &[
    Route::post(HOLD).for_guests().reported(),
    Route::delete(HOLD).for_guests().reported(),
    Route::post(SEEN).for_guests().reported(),
];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new()
        .route(HOLD, post(post_hold).delete(delete_hold))
        .route(SEEN, post(post_seen))
}

/// The app the call says it comes from, as `ios 0.9.0`: only a platform the node knows and a version, so that the
/// kept name is short and of those characters. Nothing checks that it is true.
fn claimed_client(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(client_version::HEADER)?.to_str().ok()?;
    client_version::parse(raw).map(|one| format!("{} {}", one.platform.name(), one.version))
}

async fn post_hold(
    api: Shared,
    Extension(admitted): Extension<Admitted>,
    Path((org, team, request)): Path<(String, String, String)>,
    headers: HeaderMap,
    bytes: Bytes,
) -> Response {
    let result = async {
        let (org, team) = (parse_id(&org)?, parse_id(&team)?);
        let input: HoldInput = json_body(&bytes, "hold")?;
        let (caller, client) = (caller_of(&admitted), claimed_client(&headers));
        hold(&api.node, &caller, &org, &team, &request, input, client).await
    };
    respond(result.await)
}

async fn delete_hold(
    api: Shared,
    Extension(admitted): Extension<Admitted>,
    Path((org, team, request)): Path<(String, String, String)>,
) -> Response {
    let result = (|| {
        let (org, team) = (parse_id(&org)?, parse_id(&team)?);
        take_back(&api.node, &caller_of(&admitted), &org, &team, &request)
    })();
    respond(result.map(|()| serde_json::json!({})))
}

async fn post_seen(
    api: Shared,
    Extension(admitted): Extension<Admitted>,
    Path((org, team, request)): Path<(String, String, String)>,
    bytes: Bytes,
) -> Response {
    let result = async {
        let (org, team) = (parse_id(&org)?, parse_id(&team)?);
        let input: SeenInput = json_body(&bytes, "seen")?;
        let caller = caller_of(&admitted);
        mark_seen(&api.node, &caller, &org, &team, &request, input).await
    };
    respond(result.await.map(|()| serde_json::json!({})))
}
