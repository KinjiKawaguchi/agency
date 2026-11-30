//! The owner's view of the funding of every node the account works on (docs/protocol.md, "Funding read by another
//! node"): this node's sources and each other node's answer to this node's signed read, or why it shows nothing.
//! Owner-only, a read too: it says which nodes the owner works on.
use super::{json_response, ClientApi, Route, Shared};
use agency_core::funding_overview::funding_overview;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use std::sync::Arc;

const FUNDING: &str = "/api/funding";

/// The routes below.
pub(super) const ROUTES: &[Route] = &[Route::get(FUNDING)
    .reported()
    .owner_only("only the node's owner may read the nodes' funding")];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new().route(FUNDING, get(get_funding))
}

async fn get_funding(api: Shared) -> Response {
    json_response(StatusCode::OK, &funding_overview(&api.node).await)
}
