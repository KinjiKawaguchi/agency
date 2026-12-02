//! The owner's request to set, change or take out a unit's target (docs/protocol.md, "A target, from the owner's
//! client"). The owner's alone: the root key signs the definition a target is in, so the node never signs because the
//! app asked, and holds the change for `agency root-sign` when its root key asks for presence. It calls the use case
//! the terminal's `target-set` and `target-clear` share their checks with (`agency_core::targets`).
use super::{json_body, json_response, parse_id, respond, ClientApi, Route, Shared};
use agency_core::targets::{self, TargetChange};
use agency_proto::root_change::{RootAnswer, TargetChanged, TargetClearInput, TargetInput};
use agency_proto::target::Target;
use agency_proto::Id;
use axum::body::Bytes;
use axum::extract::Path;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::post;
use axum::Router;
use std::sync::Arc;

const SET: &str = "/api/orgs/{org}/units/{unit}/targets";
const CLEAR: &str = "/api/orgs/{org}/units/{unit}/targets/clear";
const OWNER_ONLY: &str = "only the node's owner changes a unit's target";

pub(super) const ROUTES: &[Route] = &[
    Route::post(SET).owner_only(OWNER_ONLY).reported(),
    Route::post(CLEAR).owner_only(OWNER_ONLY).reported(),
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
    Path((org, unit)): Path<(String, String)>,
    bytes: Bytes,
) -> Response {
    answer(&api, &org, &unit, |unit| {
        let input: TargetInput = json_body(&bytes, "target")?;
        let target = Target::new(input.kpi, input.value, input.by);
        Ok(TargetChange::Set { unit, target })
    })
}

async fn post_clear(
    api: Shared,
    Path((org, unit)): Path<(String, String)>,
    bytes: Bytes,
) -> Response {
    answer(&api, &org, &unit, |unit| {
        let input: TargetClearInput = json_body(&bytes, "target")?;
        Ok(TargetChange::Clear {
            unit,
            kpi: input.kpi,
        })
    })
}

fn answer(
    api: &ClientApi,
    org: &str,
    unit: &str,
    change: impl FnOnce(Id) -> agency_core::Result<TargetChange>,
) -> Response {
    let result = (|| {
        let org = parse_id(org)?;
        let unit = parse_id(unit)?;
        let answered = targets::request(&api.node, &org, change(unit.clone())?)?;
        Ok((org, unit, answered))
    })();
    match result {
        Ok((_, _, RootAnswer::Pending(held))) => json_response(StatusCode::ACCEPTED, &held),
        Ok((org, unit, RootAnswer::Signed(doc))) => respond(Ok(TargetChanged {
            org,
            unit,
            version: doc.body.version,
        })),
        Err(error) => respond::<()>(Err(error)),
    }
}
