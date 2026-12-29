//! One person's or agent's scopes for the org owner. A signed-in owner's
//! page must not expose this read to other processes on the local machine.
use super::{parse_id, respond, Admitted, ClientApi, Route, Shared};
use agency_core::org_permissions::permissions;
use agency_core::{Error, ErrorKind};
use agency_proto::org_chart::ChartMemberKind;
use axum::extract::{Extension, Path};
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use std::sync::Arc;

pub(super) const ROUTES: &[Route] = &[Route::get("/api/orgs/{org}/permissions/{kind}/{id}")
    .owner_only("only the node's owner may read permissions")];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new().route(ROUTES[0].path, get(read))
}

async fn read(
    api: Shared,
    Extension(admitted): Extension<Admitted>,
    Path((org, kind, id)): Path<(String, String, String)>,
) -> Response {
    let answer = async {
        if api.node.config().has_sign_in() && !matches!(admitted, Admitted::Access(_)) {
            return Err(Error::new(
                ErrorKind::Forbidden,
                "sign in as the node's owner to read permissions",
            ));
        }
        let kind = match kind.as_str() {
            "person" => ChartMemberKind::Person,
            "agent" => ChartMemberKind::Agent,
            _ => return Err(Error::not_found("not found")),
        };
        permissions(&api.node, &parse_id(&org)?, kind, &parse_id(&id)?).await
    };
    respond(answer.await)
}
