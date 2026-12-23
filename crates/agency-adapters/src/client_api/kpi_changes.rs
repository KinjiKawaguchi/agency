//! The owner's request to state a new KPI of an org (docs/protocol.md, "A KPI, from the owner's client"). The owner's
//! alone: the root key signs the definition the KPI is in, so the node never signs because the app asked, and holds the
//! change for `agency root-sign` when its root key asks for presence. It calls the use case that checks it
//! (`agency_core::kpi_changes`).
use super::{json_body, json_response, parse_id, respond, ClientApi, Route, Shared};
use agency_core::{kpi_changes, Error};
use agency_proto::root_change::{KpiAdded, KpiInput, RootAnswer};
use axum::body::Bytes;
use axum::extract::Path;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::post;
use axum::Router;
use std::sync::Arc;

const ADD: &str = "/api/orgs/{org}/kpis";
const OWNER_ONLY: &str = "only the node's owner adds a KPI";

pub(super) const ROUTES: &[Route] = &[Route::post(ADD).owner_only(OWNER_ONLY).reported()];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new().route(ADD, post(post_add))
}

/// 202 with the handle of the change held for `agency root-sign`, or 200 with the version the root's key signed at once.
async fn post_add(api: Shared, Path(org): Path<String>, bytes: Bytes) -> Response {
    let result = (|| {
        let org = parse_id(&org)?;
        let input: KpiInput = json_body(&bytes, "KPI")?;
        let kpi = input.into_kpi().map_err(Error::bad_request)?;
        let id = kpi.id.clone();
        let answered = kpi_changes::request(&api.node, &org, kpi)?;
        Ok((org, id, answered))
    })();
    match result {
        Err(error) => respond::<()>(Err(error)),
        Ok((_, _, RootAnswer::Pending(held))) => json_response(StatusCode::ACCEPTED, &held),
        Ok((org, kpi, RootAnswer::Signed(doc))) => respond(Ok(KpiAdded {
            org,
            kpi,
            version: doc.body.version,
        })),
    }
}
