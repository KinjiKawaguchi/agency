//! The owner's device approves a draft of the org's next version (docs/protocol.md, "An approval from the owner's
//! device"): the newest version a client makes a draft from, the terms it reads for a draft before its device signs, and
//! the approval that the node signs the draft on. All are the owner's alone, and the approval is checked again by the use case (`agency_core::draft_approvals`),
//! whatever admitted it.
use super::{json_body, parse_id, respond, ClientApi, Route, Shared};
use agency_core::draft_approvals;
use agency_proto::root_approval::DraftApproval;
use agency_proto::OrgDefinition;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path};
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use std::sync::Arc;

const TERMS: &str = "/api/orgs/{org}/draft";
const APPROVE: &str = "/api/orgs/{org}/draft/approve";
const OWNER_ONLY: &str = "only the node's owner approves a draft of the org";

/// A draft is a whole version: as large as the largest version the root's node signs, and the approval around it.
const DRAFT_BODY_LIMIT: usize = agency_core::orgs::MAX_VERSION_BYTES + 16 * 1024;

pub(super) const ROUTES: &[Route] = &[
    Route::get(TERMS).owner_only(OWNER_ONLY).reported(),
    Route::post(TERMS).owner_only(OWNER_ONLY).reported(),
    Route::post(APPROVE).owner_only(OWNER_ONLY).reported(),
];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new()
        .route(
            TERMS,
            get(get_base)
                .post(post_terms)
                .layer(DefaultBodyLimit::max(DRAFT_BODY_LIMIT)),
        )
        .route(
            APPROVE,
            post(post_approve).layer(DefaultBodyLimit::max(DRAFT_BODY_LIMIT)),
        )
}

/// `DraftBase`: the newest version as it was signed, and its digest.
async fn get_base(api: Shared, Path(org): Path<String>) -> Response {
    respond(parse_id(&org).and_then(|org| draft_approvals::base(&api.node, &org)))
}

/// `DraftApprovalTerms`: the org's root, the newest version, and this node's words for the draft.
async fn post_terms(api: Shared, Path(org): Path<String>, bytes: Bytes) -> Response {
    respond((|| {
        let org = parse_id(&org)?;
        let draft: OrgDefinition = json_body(&bytes, "draft")?;
        draft_approvals::terms(&api.node, &org, &draft)
    })())
}

/// 200 with `DraftApproved` once the draft is signed on the approval.
async fn post_approve(api: Shared, Path(org): Path<String>, bytes: Bytes) -> Response {
    let parsed = (|| {
        let org = parse_id(&org)?;
        let input: DraftApproval = json_body(&bytes, "approval of a draft")?;
        Ok((org, input))
    })();
    let (org, input) = match parsed {
        Ok(parsed) => parsed,
        Err(error) => return respond::<()>(Err(error)),
    };
    respond(draft_approvals::approve(&api.node, &org, &input).await)
}
