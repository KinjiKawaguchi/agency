//! How the org is doing in one read (docs/protocol.md, "Progress"): what every team on every node shipped, what the
//! members put in, the ratios between them, and the funding. Owner-only, a read too: it is the org's numbers, and
//! says which nodes the owner works on.
use super::{refuse, respond, ClientApi, Route, Shared};
use agency_core::progress::org_progress;
use axum::extract::{Path, Query};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use std::collections::HashMap;
use std::sync::Arc;

const PROGRESS: &str = "/api/orgs/{org}/progress";

pub(super) const ROUTES: &[Route] = &[Route::get(PROGRESS)
    .reported()
    .owner_only("only the node's owner may read the org's progress")];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new().route(PROGRESS, get(get_progress))
}

/// The progress of an org over the last `days` days (default 7, at most 90).
async fn get_progress(
    axum::extract::State(api): Shared,
    Path(org): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let days = match query.get("days").map(|raw| raw.parse::<u32>()) {
        None => None,
        Some(Ok(days)) => Some(days),
        Some(Err(_)) => return refuse(StatusCode::BAD_REQUEST, "days must be a number"),
    };
    let result = async {
        let org = super::parse_id(&org)?;
        let mut progress = org_progress(&api.node, &org, days).await?;
        crate::budget::plan_progress(&api.node, &org, &mut progress).await?;
        Ok(progress)
    };
    respond(result.await)
}
