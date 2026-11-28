//! The owner's tickets of an org (docs/protocol.md, "Tickets"): every team's epics and tickets with their
//! priority, for the screen the owner orders the work on. Owner-only, a read too, like the org's history.
use super::{is_owner_request, refuse, respond, Admitted, ClientApi, Route, Shared};
use agency_core::tickets::org_tickets;
use agency_core::Error;
use agency_proto::Id;
use axum::extract::{Extension, Path, Request, State};
use axum::http::StatusCode;
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use std::sync::Arc;

const TICKETS: &str = "/api/orgs/{org}/tickets";

/// The routes below.
pub(super) const ROUTES: &[Route] = &[Route::get(TICKETS).reported()];

/// Lets the owner through and refuses everyone else (a guest, a claimant, another sign-in): the order of
/// the work is the owner's to see and set.
async fn require_owner(
    State(api): Shared,
    Extension(admitted): Extension<Admitted>,
    request: Request,
    next: Next,
) -> Response {
    if !is_owner_request(&api, &admitted) {
        return refuse(
            StatusCode::FORBIDDEN,
            "only the node's owner may read the org's tickets",
        );
    }
    next.run(request).await
}

pub(super) fn routes(api: Arc<ClientApi>) -> Router<Arc<ClientApi>> {
    Router::new()
        .route(TICKETS, get(get_tickets))
        .route_layer(middleware::from_fn_with_state(api, require_owner))
}

/// The tickets of every team of the org, and the teams that have none here with the reason.
async fn get_tickets(api: Shared, Path(org): Path<String>) -> Response {
    let result = async {
        let org = Id::parse(&org).map_err(|_| Error::not_found("not found"))?;
        org_tickets(&api.node, &org).await
    };
    respond(result.await)
}
