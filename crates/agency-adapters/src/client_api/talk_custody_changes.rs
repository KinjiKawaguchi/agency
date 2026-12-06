//! The owner's request to say which devices may write to a team's agents (docs/protocol.md, "Who may write, from the
//! owner's client"). The owner's alone: the root key signs the definition the setting is in, so the node never signs
//! because the app asked, and holds the change for `agency root-sign` when its root key asks for presence, and always
//! when it lets browsers write. It calls the use case that checks it (`agency_core::talk_custody_changes`).
use super::{json_body, json_response, parse_id, respond, ClientApi, Route, Shared};
use agency_core::talk_custody_changes::{self, TalkCustodyChange};
use agency_proto::root_change::{RootAnswer, TalkCustodyChanged, TalkCustodyInput};
use axum::body::Bytes;
use axum::extract::Path;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::post;
use axum::Router;
use std::sync::Arc;

const SET: &str = "/api/orgs/{org}/teams/{team}/talk-custody";
const OWNER_ONLY: &str = "only the node's owner says who may write to a team's agents";

pub(super) const ROUTES: &[Route] = &[Route::post(SET).owner_only(OWNER_ONLY).reported()];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new().route(SET, post(post_set))
}

/// 202 with the handle of the change held for `agency root-sign`, or 200 with the version the root's key signed at once.
async fn post_set(
    api: Shared,
    Path((org, team)): Path<(String, String)>,
    bytes: Bytes,
) -> Response {
    let result = (|| {
        let org = parse_id(&org)?;
        let team = parse_id(&team)?;
        let input: TalkCustodyInput = json_body(&bytes, "talk custody")?;
        let change = TalkCustodyChange {
            team: team.clone(),
            custody: input.custody,
        };
        let answered = talk_custody_changes::request(&api.node, &org, change)?;
        Ok((org, team, answered))
    })();
    match result {
        Err(error) => respond::<()>(Err(error)),
        Ok((_, _, RootAnswer::Pending(held))) => json_response(StatusCode::ACCEPTED, &held),
        Ok((org, team, RootAnswer::Signed(doc))) => respond(Ok(TalkCustodyChanged {
            org,
            team,
            version: doc.body.version,
        })),
    }
}
