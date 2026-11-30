//! A route served in two versions of the Client API, for the node's tests only (`test-routes`; agency#1092): it is
//! how a route whose answer changes with version N keeps answering N-1 to an app that says nothing. Version 1
//! answers `{ "name" }`, version 2 renames the field to `{ "label" }`, as a breaking change would.
use super::api_version::{served, AskedApi};
use super::{refuse, ClientApi};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Json, Router};
use serde_json::json;
use std::sync::Arc;

pub(super) const PATH: &str = "/api/test/versioned";

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new().route(PATH, get(versioned))
}

async fn versioned(Extension(asked): Extension<AskedApi>) -> Response {
    match served(asked, 1, 2) {
        Ok(1) => Json(json!({ "name": "acme" })).into_response(),
        Ok(_) => Json(json!({ "label": "acme" })).into_response(),
        Err(message) => refuse(StatusCode::BAD_REQUEST, &message),
    }
}
