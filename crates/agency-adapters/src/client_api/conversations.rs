//! The account's conversations with agents (docs/protocol.md, "Messages to agents"): the agents it may talk to, and one
//! conversation. Owner-only: a guest writes to no agent and reads no conversation.
use super::{json_body, respond, ClientApi, Route, Shared};
use agency_core::conversations::{conversation, conversation_list, mark_read};
use agency_core::Error;
use agency_proto::conversation_answers::{ReadMarked, ReadThrough};
use agency_proto::Id;
use axum::body::Bytes;
use axum::extract::Path;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use std::sync::Arc;

const LIST: &str = "/api/conversations";
const ONE: &str = "/api/orgs/{org}/teams/{team}/conversations/{target}";
const READ: &str = "/api/orgs/{org}/teams/{team}/conversations/{target}/read";

/// The routes below.
pub(super) const ROUTES: &[Route] = &[
    Route::get(LIST)
        .reported()
        .owner_only("only the node's owner talks to agents"),
    Route::get(ONE)
        .reported()
        .owner_only("only the node's owner talks to agents"),
    Route::post(READ)
        .reported()
        .owner_only("only the node's owner talks to agents"),
];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new()
        .route(LIST, get(get_list))
        .route(ONE, get(get_one))
        .route(READ, post(post_read))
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

/// Moves the conversation's read mark to the entry a client has shown, and answers the conversation's `unread`.
async fn post_read(
    api: Shared,
    Path((org, team, target)): Path<(String, String, String)>,
    bytes: Bytes,
) -> Response {
    let result = (|| {
        let input: ReadThrough = json_body(&bytes, "read mark")?;
        if let Some(problem) = input.problem() {
            return Err(Error::bad_request(problem));
        }
        let unknown = || Error::not_found("no such conversation");
        let (org, team) = (
            Id::parse(&org).map_err(|_| unknown())?,
            Id::parse(&team).map_err(|_| unknown())?,
        );
        let unread = mark_read(&api.node, &org, &team, &target, &input.through)?;
        Ok(ReadMarked { unread })
    })();
    respond(result)
}
