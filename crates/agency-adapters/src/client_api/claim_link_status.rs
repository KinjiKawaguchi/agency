//! Only the owner who could make this invitation can ask where it stands.
use super::{refuse, respond, ClientApi, Route, Shared};
use agency_core::{claims, Error};
use agency_proto::Id;
use axum::extract::{rejection::PathRejection, MatchedPath, Path, Request, State};
use axum::http::{Method, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use std::sync::Arc;

const PATH: &str = "/api/orgs/{org}/seats/{seat}/claim-link-status";
pub(super) const MISSING: &str = "invitation status not found";
pub(super) const ROUTES: &[Route] = &[Route::get(PATH).reported().owner_only(MISSING)];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new().route(PATH, get(read))
}

/// The guard checks the selected route before it looks for a guest or claimant.
pub(super) fn asks_status(request: &Request) -> bool {
    matches!(*request.method(), Method::GET | Method::HEAD)
        && request
            .extensions()
            .get::<MatchedPath>()
            .is_some_and(|path| path.as_str() == PATH)
}

fn bad_request() -> Response {
    refuse(StatusCode::BAD_REQUEST, "expected just an org and a seat")
}

async fn read(
    State(api): Shared,
    path: Result<Path<(String, String)>, PathRejection>,
    request: Request,
) -> Response {
    let Ok(Path((org, seat))) = path else {
        return bad_request();
    };
    let (Ok(org), Ok(seat)) = (Id::parse(&org), Id::parse(&seat)) else {
        return bad_request();
    };
    if request.uri().query().is_some()
        || axum::body::to_bytes(request.into_body(), 0).await.is_err()
    {
        return bad_request();
    }
    let found = tokio::task::spawn_blocking(move || claims::link_status(&api.node, &org, &seat))
        .await
        .unwrap_or_else(|_| Err(Error::internal("could not read invitation status")));
    respond(found.and_then(|status| status.ok_or_else(|| Error::not_found(MISSING))))
}
