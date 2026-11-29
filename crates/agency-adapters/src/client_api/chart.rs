//! The route of an org's chart (docs/protocol.md, "Org chart"): the units, the people and agents in them, who
//! reports to whom, and what waits in each team, worked out by the node. A guest does not reach it (the guard:
//! the chart names each team's node and what waits in teams a guest does not address, none of which a guest
//! reads), and a claimant does not either.
use super::{parse_id, respond, ClientApi, Route, Shared};
use agency_core::org_chart::org_chart;
use axum::extract::Path;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use std::sync::Arc;

/// The routes below.
pub(super) const ROUTES: &[Route] = &[Route::get("/api/orgs/{org}/chart").reported()];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new().route(ROUTES[0].path, get(get_chart))
}

async fn get_chart(api: Shared, Path(org): Path<String>) -> Response {
    let chart = async {
        let org = parse_id(&org)?;
        org_chart(&api.node, &org).await
    };
    respond(chart.await)
}
