//! The owner's request to set, change or take away a unit's weekly budget (docs/protocol.md, "A unit's budget, from the
//! owner's client"). The owner's alone: the root key signs the definition a budget is in, so the node never signs
//! because the app asked, and holds the change for `agency root-sign` when its root key asks for presence. It calls the
//! use case whose checks are those of `agency unit-budget` (`agency_core::unit_budget_changes`).
use super::{json_body, json_response, parse_id, respond, ClientApi, Route, Shared};
use agency_core::unit_budget_changes::{self, UnitBudgetChange};
use agency_proto::root_change::{RootAnswer, UnitBudgetChanged, UnitBudgetHeld, UnitBudgetInput};
use agency_proto::Id;
use axum::body::Bytes;
use axum::extract::Path;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::post;
use axum::Router;
use std::sync::Arc;

const SET: &str = "/api/orgs/{org}/units/{unit}/budget";
const CLEAR: &str = "/api/orgs/{org}/units/{unit}/budget/clear";
const OWNER_ONLY: &str = "only the node's owner changes a unit's budget";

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
/// the root's key signed at once; both name the units left given more than they have.
async fn post_set(
    api: Shared,
    Path((org, unit)): Path<(String, String)>,
    bytes: Bytes,
) -> Response {
    answer(&api, &org, &unit, || {
        let input: UnitBudgetInput = json_body(&bytes, "budget")?;
        Ok(Some(input.weekly_budget_usd))
    })
}

/// The body is `{}`: the unit in the path is all the change names.
async fn post_clear(
    api: Shared,
    Path((org, unit)): Path<(String, String)>,
    bytes: Bytes,
) -> Response {
    answer(&api, &org, &unit, || {
        let _: Empty = json_body(&bytes, "budget")?;
        Ok(None)
    })
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}

fn answer(
    api: &ClientApi,
    org: &str,
    unit: &str,
    budget: impl FnOnce() -> agency_core::Result<Option<u32>>,
) -> Response {
    let result = (|| {
        let org = parse_id(org)?;
        let unit = parse_id(unit)?;
        let change = UnitBudgetChange {
            unit: unit.clone(),
            weekly_budget_usd: budget()?,
        };
        let answered = unit_budget_changes::request(&api.node, &org, change)?;
        Ok((org, unit, answered))
    })();
    let (org, unit, answered) = match result {
        Ok(answered) => answered,
        Err(error) => return respond::<()>(Err(error)),
    };
    let exceeded: Vec<Id> = answered.exceeded;
    match answered.answer {
        RootAnswer::Pending(held) => json_response(
            StatusCode::ACCEPTED,
            &UnitBudgetHeld {
                pending: held.pending,
                message: held.message,
                exceeded,
            },
        ),
        RootAnswer::Signed(doc) => respond(Ok(UnitBudgetChanged {
            org,
            unit,
            version: doc.body.version,
            exceeded,
        })),
    }
}
