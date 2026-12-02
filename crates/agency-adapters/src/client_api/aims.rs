//! The owner's request to state or take out the aim of a project (docs/protocol.md, "An aim, from the owner's
//! client"). The owner's alone: the root key signs the plan an aim is in, so the node never signs because the app
//! asked, and holds the change for `agency root-sign` when its root key asks for presence. It calls the use case
//! the terminal's `plan-aim` and `plan-unaim` share their checks with (`agency_core::aims`).
use super::{json_body, json_response, parse_id, respond, ClientApi, Route, Shared};
use agency_core::aims::{self, AimChange};
use agency_core::Error;
use agency_proto::root_change::{AimChanged, AimInput, RootAnswer};
use axum::body::Bytes;
use axum::extract::Path;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::post;
use axum::Router;
use std::sync::Arc;

const SET: &str = "/api/orgs/{org}/teams/{team}/aims";
const CLEAR: &str = "/api/orgs/{org}/teams/{team}/aims/clear";
const OWNER_ONLY: &str = "only the node's owner changes the aim of a project";

pub(super) const ROUTES: &[Route] = &[
    Route::post(SET).owner_only(OWNER_ONLY),
    Route::post(CLEAR).owner_only(OWNER_ONLY),
];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new()
        .route(SET, post(post_set))
        .route(CLEAR, post(post_clear))
}

/// 202 with the handle of the change held for the root key's presence (`agency root-sign`), or 200 with the version
/// the root's key signed at once.
async fn post_set(
    api: Shared,
    Path((org, team)): Path<(String, String)>,
    bytes: Bytes,
) -> Response {
    answer(&api, &org, &team, &bytes, false)
}

async fn post_clear(
    api: Shared,
    Path((org, team)): Path<(String, String)>,
    bytes: Bytes,
) -> Response {
    answer(&api, &org, &team, &bytes, true)
}

fn answer(api: &ClientApi, org: &str, team: &str, bytes: &Bytes, clears: bool) -> Response {
    let result = (|| {
        let org = parse_id(org)?;
        let team = parse_id(team)?;
        let input: AimInput = json_body(bytes, "aim change")?;
        let change = match (clears, input.replaces) {
            (true, Some(_)) => {
                return Err(Error::bad_request(
                    "a change that takes an aim out has no `replaces`",
                ))
            }
            (true, None) => AimChange::Clear {
                team: team.clone(),
                epic: input.epic,
                kpi: input.kpi,
            },
            (false, replaces) => AimChange::Set {
                team: team.clone(),
                epic: input.epic,
                kpi: input.kpi,
                replaces,
            },
        };
        let answered = aims::request(&api.node, &org, change)?;
        Ok((org, team, answered))
    })();
    match result {
        Ok((_, _, RootAnswer::Pending(held))) => json_response(StatusCode::ACCEPTED, &held),
        Ok((org, team, RootAnswer::Signed(doc))) => respond(Ok(AimChanged {
            org,
            team,
            version: doc.body.version,
        })),
        Err(error) => respond::<()>(Err(error)),
    }
}
