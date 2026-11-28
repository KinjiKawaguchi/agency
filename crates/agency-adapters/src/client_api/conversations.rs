//! The account's conversations with agents (docs/protocol.md, "Messages to agents"): the agents it may talk to, and one
//! conversation. Owner-only: a guest writes to no agent and reads no conversation.
use super::{respond, ClientApi, Route, Shared};
use agency_core::conversations::{conversation, conversation_list};
use agency_core::Error;
use agency_proto::Id;
use axum::extract::Path;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use std::sync::Arc;

const LIST: &str = "/api/conversations";
const ONE: &str = "/api/orgs/{org}/teams/{team}/conversations/{target}";

/// The routes below.
pub(super) const ROUTES: &[Route] = &[
    Route::get(LIST)
        .reported()
        .owner_only("only the node's owner talks to agents"),
    Route::get(ONE)
        .reported()
        .owner_only("only the node's owner talks to agents"),
];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new()
        .route(LIST, get(get_list))
        .route(ONE, get(get_one))
}

/// The agents the account may talk to, newest conversation first, and the teams whose agents could not be read.
async fn get_list(api: Shared) -> Response {
    respond(conversation_list(&api.node).await)
}

/// One conversation, oldest entry first.
async fn get_one(
    api: Shared,
    Path((org, team, target)): Path<(String, String, String)>,
) -> Response {
    let result = async {
        let unknown = || Error::not_found("no such conversation");
        let (org, team) = (
            Id::parse(&org).map_err(|_| unknown())?,
            Id::parse(&team).map_err(|_| unknown())?,
        );
        conversation(&api.node, &org, &team, &target).await
    };
    respond(result.await)
}
