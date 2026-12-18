//! The owner's device approves a change the root's node holds (docs/protocol.md, "An approval of a held change"): the
//! terms a client reads before its device signs, and the approval that the node signs the change on. Both are the
//! owner's alone, and the approval is checked again by the use case (`agency_core::held_approvals`), whatever admitted it.
use super::{json_body, parse_id, respond, ClientApi, Route, Shared};
use agency_core::held_approvals;
use agency_proto::held_approval::HeldApproval;
use agency_proto::Signed;
use axum::body::Bytes;
use axum::extract::Path;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use std::sync::Arc;

const TERMS: &str = "/api/orgs/{org}/root-changes/{id}/approval";
const APPROVE: &str = "/api/orgs/{org}/root-changes/{id}/approve";
const OWNER_ONLY: &str = "only the node's owner approves a change held for the root key";

pub(super) const ROUTES: &[Route] = &[
    Route::get(TERMS).owner_only(OWNER_ONLY).reported(),
    Route::post(APPROVE).owner_only(OWNER_ONLY).reported(),
];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new()
        .route(TERMS, get(get_terms))
        .route(APPROVE, post(post_approve))
}

/// `HeldApprovalTerms`: the org's root, the newest version, and the change as this node holds it.
async fn get_terms(api: Shared, Path((org, id)): Path<(String, String)>) -> Response {
    respond((|| {
        let org = parse_id(&org)?;
        held_approvals::terms(&api.node, &org, &id)
    })())
}

/// 200 with `HeldApproved` once the change is signed on the approval.
async fn post_approve(
    api: Shared,
    Path((org, id)): Path<(String, String)>,
    bytes: Bytes,
) -> Response {
    let parsed = (|| {
        let org = parse_id(&org)?;
        let signed: Signed<HeldApproval> = json_body(&bytes, "approval")?;
        Ok((org, signed))
    })();
    let (org, signed) = match parsed {
        Ok(parsed) => parsed,
        Err(error) => return respond::<()>(Err(error)),
    };
    respond(held_approvals::approve(&api.node, &org, &id, &signed).await)
}
