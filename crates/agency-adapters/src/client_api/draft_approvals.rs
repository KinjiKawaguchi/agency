//! The owner's device approves a draft of the org's next version (docs/protocol.md, "An approval from the owner's
//! device"): the newest version a client makes a draft from, the terms it reads for a draft before its device signs, and
//! the approval that the node signs the draft on, or asks the owner for the root key first, and where that prompt
//! stands. All are the owner's alone, and the approval is checked again by the use case (`agency_core::draft_approvals`),
//! whatever admitted it.
use super::claims::is_owners_sign_in;
use super::{json_body, parse_id, respond, Admitted, ClientApi, Route, Shared};
use agency_core::draft_approvals::{self, Approved};
use agency_core::draft_presence::{self, Asker, DraftPrompt};
use agency_core::Error;
use agency_proto::root_approval::DraftApproval;
use agency_proto::{Id, OrgDefinition};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use std::collections::HashMap;
use std::sync::Arc;

const TERMS: &str = "/api/orgs/{org}/draft";
const APPROVE: &str = "/api/orgs/{org}/draft/approve";
const ASKED: &str = "/api/orgs/{org}/draft/asked/{once}";
const OWNER_ONLY: &str = "only the node's owner approves a draft of the org";

/// A draft is a whole version: as large as the largest version the root's node signs, and the approval around it.
const DRAFT_BODY_LIMIT: usize = agency_core::orgs::MAX_VERSION_BYTES + 16 * 1024;

pub(super) const ROUTES: &[Route] = &[
    Route::get(TERMS).owner_only(OWNER_ONLY).reported(),
    Route::post(TERMS).owner_only(OWNER_ONLY).reported(),
    Route::post(APPROVE).owner_only(OWNER_ONLY).reported(),
    Route::get(ASKED).owner_only(OWNER_ONLY).reported(),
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
        .route(ASKED, get(get_asked))
}

type Queries = Query<HashMap<String, String>>;

/// Who asks: `?presence=screen` is a client's word that it can wait for the owner at the machine's screen.
fn asker(admitted: &Admitted, query: &HashMap<String, String>) -> Result<Asker, Error> {
    let waits = match query.get("presence").map(String::as_str) {
        None => false,
        Some("screen") => true,
        Some(_) => return Err(Error::bad_request("presence is \"screen\" or left out")),
    };
    Ok(Asker {
        waits,
        is_owners_sign_in: is_owners_sign_in(admitted),
    })
}

/// `DraftBase`: the newest version as it was signed, and its digest.
async fn get_base(
    State(api): Shared,
    Extension(admitted): Extension<Admitted>,
    Path(org): Path<String>,
    Query(query): Queries,
) -> Response {
    respond((|| {
        let org = parse_id(&org)?;
        draft_approvals::base(&api.node, &org, asker(&admitted, &query)?)
    })())
}

/// `DraftApprovalTerms`: the org's root, the newest version, and this node's words for the draft.
async fn post_terms(
    State(api): Shared,
    Extension(admitted): Extension<Admitted>,
    Path(org): Path<String>,
    Query(query): Queries,
    bytes: Bytes,
) -> Response {
    respond((|| {
        let org = parse_id(&org)?;
        let draft: OrgDefinition = json_body(&bytes, "draft")?;
        draft_approvals::terms(&api.node, &org, &draft, asker(&admitted, &query)?)
    })())
}

/// 200 with `DraftApproved` once the draft is signed on the approval, or 202 with `DraftAsked` while the owner is asked
/// for the root key on the node's screen.
async fn post_approve(
    State(api): Shared,
    Extension(admitted): Extension<Admitted>,
    Path(org): Path<String>,
    Query(query): Queries,
    bytes: Bytes,
) -> Response {
    let result = async {
        let org = parse_id(&org)?;
        let input: DraftApproval = json_body(&bytes, "approval of a draft")?;
        let asker = asker(&admitted, &query)?;
        let approved = draft_approvals::approve(&api.node, &org, &input, asker).await?;
        Ok((org, approved))
    };
    match result.await {
        Ok((_, Approved::Signed(approved))) => respond(Ok(approved)),
        Ok((org, Approved::Asked(prompt))) => ask_on_screen(&api, &org, *prompt),
        Err(error) => respond::<()>(Err(error)),
    }
}

/// Answers where the draft stands, and waits for the owner at the prompt meanwhile: a client gives a request seconds, and
/// the owner may take minutes.
fn ask_on_screen(api: &Arc<ClientApi>, org: &Id, prompt: DraftPrompt) -> Response {
    let asked = draft_presence::asked(&api.node, org, prompt.once());
    let node = Arc::clone(&api.node);
    tokio::spawn(async move {
        let asking = Arc::clone(&node);
        let answered = tokio::task::spawn_blocking(move || {
            let mut prompt = prompt;
            let answer = draft_presence::answer(&asking, &mut prompt);
            (prompt, answer)
        });
        // A task that ended without an answer dropped the prompt, which then counts as refused.
        if let Ok((prompt, answer)) = answered.await {
            draft_presence::settle(&node, prompt, answer).await;
        }
    });
    match asked {
        Ok(asked) => super::json_response(StatusCode::ACCEPTED, &asked),
        Err(error) => respond::<()>(Err(error)),
    }
}

/// `DraftAsked`: where the draft stands that the approval `once` approved.
async fn get_asked(State(api): Shared, Path((org, once)): Path<(String, String)>) -> Response {
    respond(parse_id(&org).and_then(|org| draft_presence::asked(&api.node, &org, &once)))
}
