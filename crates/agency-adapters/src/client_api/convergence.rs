//! Which version of an org's definition each node of the org holds, and each team's state (docs/protocol.md,
//! "Convergence"). Owner-only, a read too: it says which nodes the owner works on.
use super::{respond, ClientApi, Route, Shared};
use agency_core::convergence::org_convergence;
use axum::extract::Path;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use std::sync::Arc;

const CONVERGENCE: &str = "/api/orgs/{org}/convergence";

pub(super) const ROUTES: &[Route] = &[Route::get(CONVERGENCE)
    .reported()
    .owner_only("only the node's owner may read which version each node holds")];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new().route(CONVERGENCE, get(get_convergence))
}

async fn get_convergence(axum::extract::State(api): Shared, Path(org): Path<String>) -> Response {
    let result = async {
        let org = super::parse_id(&org)?;
        org_convergence(&api.node, &org).await
    };
    respond(result.await)
}
