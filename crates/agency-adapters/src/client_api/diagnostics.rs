//! `POST /api/diagnostics`: the crashes and hangs an app reports of itself to its owner's own node (docs/protocol.md,
//! "Diagnostics"). It is a write like any other, so the guard has already asked for the write token, and it is the
//! owner's alone: a guest, or any other sign-in, is refused there and writes nothing. A body over 64 KiB is refused
//! before the handler runs, by the limit the whole Client API has (`BODY_LIMIT`), which a test holds to the protocol's.
use super::{json_response, refuse, status_of, ClientApi, Route, Shared};
use agency_core::diagnostics::{receive, Refused};
use agency_proto::diagnostics::DiagnosticIntake;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;
use axum::routing::post;
use axum::Router;
use std::sync::Arc;

pub(super) const ROUTES: &[Route] =
    &[Route::post("/api/diagnostics").owner_only("only the node's owner may send diagnostics")];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new().route(ROUTES[0].path, post(post_diagnostics))
}

async fn post_diagnostics(State(api): Shared, bytes: Bytes) -> Response {
    let Ok(intake) = serde_json::from_slice::<DiagnosticIntake>(&bytes) else {
        return refuse(StatusCode::BAD_REQUEST, "malformed diagnostics report");
    };
    match receive(api.diagnostics.as_ref(), api.node.now(), intake) {
        Ok(answer) => json_response(StatusCode::OK, &answer),
        Err(Refused::Malformed(reason)) => refuse(StatusCode::BAD_REQUEST, &reason),
        Err(Refused::Full {
            retry_after_seconds,
        }) => {
            let mut response = refuse(
                StatusCode::TOO_MANY_REQUESTS,
                "the node holds as many diagnostics as it takes; try again later",
            );
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(retry_after_seconds));
            response
        }
        Err(Refused::Failed(error)) => {
            refuse(status_of(error.kind), "the diagnostics could not be kept")
        }
    }
}
