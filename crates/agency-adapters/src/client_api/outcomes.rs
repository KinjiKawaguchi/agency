//! The routes of the outcome analysis (docs/protocol.md, "Outcomes"). Business data: every route is owner-only,
//! a read as well as the write, unlike the rest of the Client API, because someone who may read a team's board
//! must not read the revenue.
use super::{json_body, refuse, respond, ClientApi, Route, Shared};
use agency_core::{outcome_readings, outcomes, unit_readings};
use agency_proto::observation::ObservationInput;
use agency_proto::Id;
use axum::body::Bytes;
use axum::extract::{Path, Query};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use std::collections::HashMap;
use std::sync::Arc;

/// What anyone but the owner is told on these routes.
const OWNER_ONLY: &str = "only the node's owner may read or enter the org's numbers";

/// The routes below, every one the owner's alone.
pub(super) const ROUTES: &[Route] = &[
    Route::get(OUTCOMES).reported().owner_only(OWNER_ONLY),
    Route::get(OBSERVATIONS).reported().owner_only(OWNER_ONLY),
    Route::post(OBSERVATIONS).reported().owner_only(OWNER_ONLY),
    Route::get(READINGS).reported().owner_only(OWNER_ONLY),
    Route::get(UNIT_READINGS).reported().owner_only(OWNER_ONLY),
];
const OUTCOMES: &str = "/api/orgs/{org}/outcomes";
const OBSERVATIONS: &str = "/api/orgs/{org}/outcomes/observations";
const READINGS: &str = "/api/orgs/{org}/outcomes/readings";
const UNIT_READINGS: &str = "/api/orgs/{org}/units/{unit}/readings";

/// The routes of the numbers and of the readings of them.
pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new()
        .route(OUTCOMES, get(get_outcomes))
        .route(OBSERVATIONS, get(get_history).post(post_observation))
        .route(READINGS, get(get_readings))
        .route(UNIT_READINGS, get(get_unit_readings))
}

fn org_of(raw: &str) -> Result<Id, agency_core::Error> {
    Id::parse(raw).map_err(|_| agency_core::Error::not_found("not found"))
}

async fn get_outcomes(
    api: Shared,
    Path(org): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let days = match query.get("days").map(|raw| raw.parse::<u32>()) {
        None => None,
        Some(Ok(days)) => Some(days),
        Some(Err(_)) => return refuse(StatusCode::BAD_REQUEST, "days must be a number"),
    };
    respond(org_of(&org).and_then(|org| outcomes::outcomes(&api.node, &org, days)))
}

async fn get_readings(api: Shared, Path(org): Path<String>) -> Response {
    let result = async {
        let org = org_of(&org)?;
        outcome_readings::readings(&api.node, &org).await
    };
    respond(result.await)
}

async fn get_unit_readings(api: Shared, Path((org, unit)): Path<(String, String)>) -> Response {
    let result = async {
        let org = org_of(&org)?;
        let unit = org_of(&unit)?;
        unit_readings::unit_readings(&api.node, &org, &unit).await
    };
    respond(result.await)
}

async fn get_history(
    api: Shared,
    Path(org): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let Some(kpi) = query.get("kpi").and_then(|raw| Id::parse(raw).ok()) else {
        return refuse(StatusCode::BAD_REQUEST, "kpi must be the id of a KPI");
    };
    let limit = match query.get("limit").map(|raw| raw.parse::<u32>()) {
        None => None,
        Some(Ok(limit)) => Some(limit),
        Some(Err(_)) => return refuse(StatusCode::BAD_REQUEST, "limit must be a number"),
    };
    respond(org_of(&org).and_then(|org| outcomes::history(&api.node, &org, &kpi, limit)))
}

async fn post_observation(api: Shared, Path(org): Path<String>, bytes: Bytes) -> Response {
    let result = async {
        let org = org_of(&org)?;
        let input: ObservationInput = json_body(&bytes, "observation")?;
        outcomes::record(&api.node, &org, input).await
    };
    respond(result.await)
}
