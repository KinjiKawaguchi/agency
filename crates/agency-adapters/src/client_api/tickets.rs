//! The owner's tickets of an org (docs/protocol.md, "Tickets"): every team's epics and tickets with their
//! priority, for the screen the owner orders the work on. Owner-only, a read too, like the org's history.
use super::{respond, ClientApi, Route, Shared};
use agency_core::tickets::org_tickets;
use agency_core::Error;
use agency_proto::Id;
use axum::extract::Path;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use std::sync::Arc;

const TICKETS: &str = "/api/orgs/{org}/tickets";

/// The routes below.
pub(super) const ROUTES: &[Route] = &[Route::get(TICKETS)
    .reported()
    .owner_only("only the node's owner may read the org's tickets")];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new().route(TICKETS, get(get_tickets))
}

/// The tickets of every team of the org, and the teams that have none here with the reason.
async fn get_tickets(api: Shared, Path(org): Path<String>) -> Response {
    let result = async {
        let org = Id::parse(&org).map_err(|_| Error::not_found("not found"))?;
        org_tickets(&api.node, &org).await
    };
    respond(result.await)
}
