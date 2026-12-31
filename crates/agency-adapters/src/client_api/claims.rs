//! The owner's side of a claim (docs/protocol.md, "Claim link"): a seat's link made, the claims that wait for a
//! person's browser to be confirmed, listed for the Devices screen to compare their pairing codes, and confirmed or
//! refused. They call the
//! use cases the terminal's `agency claims` calls. The routes are not in the table of a guest or a claimant, so the
//! guard answers either 403; a write has the write token and the owner's sign-in like any other.
use super::{json_body, parse_id, respond, Admitted, ClientApi, Route, Shared};
use agency_core::claim_presence;
use agency_core::claims::{self, ClientConfirmation};
use agency_core::Error;
use agency_proto::claim::{
    claim_id, parse_claim_id, ClaimConfirmInput, ClaimConfirmed, ClaimLink, ClaimLinkInput,
    ClaimList, WaitingClaim,
};
use agency_proto::{Id, Timestamp};
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use std::sync::Arc;

pub(super) const ROUTES: &[Route] = &[
    Route::get("/api/claims").reported(),
    Route::post("/api/claims/{id}/confirm").reported(),
    Route::post("/api/claims/{id}/reject").reported(),
    Route::post("/api/orgs/{org}/seats/{seat}/claim-link")
        .owner_only("only the node's owner makes a claim link")
        .reported(),
];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new()
        .route(ROUTES[0].path, get(get_claims))
        .route(ROUTES[1].path, post(post_confirm))
        .route(ROUTES[2].path, post(post_reject))
        .route(ROUTES[3].path, post(post_claim_link))
}

/// The link `agency seat-invite` would print, made by the same use case. The answer holds the link's code, and like
/// every answer of the Client API it is not to be stored.
async fn post_claim_link(
    State(api): Shared,
    Path((org, seat)): Path<(String, String)>,
    bytes: Bytes,
) -> Response {
    let result = async {
        let (org, seat) = (parse_id(&org)?, parse_id(&seat)?);
        let input: ClaimLinkInput = json_body(&bytes, "claim link")?;
        let made = claims::seat_invite_from_client(&api.node, &org, seat, &input.email).await?;
        Ok(ClaimLink {
            link: made.link,
            email: made.email,
            local_only: made.local_only,
        })
    };
    respond(result.await)
}

/// The org and seat a path's claim id names; not found for a text that is none, as for a claim that is not there.
fn named(raw: &str) -> Result<(agency_proto::Id, agency_proto::Id), Error> {
    parse_claim_id(raw).ok_or_else(|| Error::not_found("no such claim"))
}

/// The claims that wait. `is_by_sign_in` says whether the asker's confirm may raise the node's prompt: only then is
/// each held claim's prompt told.
fn waiting(node: &agency_core::Node, is_by_sign_in: bool) -> Result<ClaimList, Error> {
    let claims = claims::pending(node)?
        .into_iter()
        .map(|claim| {
            let redeemed_at = Timestamp::parse(&claim.redeemed_at)
                .map_err(|_| Error::internal("a claim's time is malformed"))?;
            let screen_prompt = match is_by_sign_in {
                true => claim_presence::state(node, &claim.org, &claim.seat)?,
                false => None,
            };
            Ok(WaitingClaim {
                screen_prompt,
                id: claim_id(&claim.org, &claim.seat),
                org: claim.org,
                seat: claim.seat,
                seat_label: claim.seat_label,
                device_label: claim.device_label,
                pairing_code: claim.pairing_code,
                redeemed_at,
            })
        })
        .collect::<Result<_, Error>>()?;
    Ok(ClaimList { claims })
}

/// Whether this request came in by the owner's sign-in, which is the only one admitted as `Access`: the one kind of
/// request that may raise the node's presence prompt. A local one never does, since any process on the machine can
/// send it.
pub(super) fn is_owners_sign_in(admitted: &Admitted) -> bool {
    matches!(admitted, Admitted::Access(_))
}

async fn get_claims(State(api): Shared, Extension(admitted): Extension<Admitted>) -> Response {
    respond(waiting(&api.node, is_owners_sign_in(&admitted)))
}

/// Puts the node's presence prompt up for the held confirmation `held`, and signs it once the owner allows it. The
/// request is answered meanwhile: a client gives it seconds, and the owner may take minutes.
fn ask_on_screen(api: Arc<ClientApi>, org: &Id, held: &str) {
    let prompt = match claim_presence::raise(&api.node, org, held) {
        Ok(Some(prompt)) => prompt,
        Ok(None) => return,
        Err(error) => return (api.log)(&format!("no presence prompt for a claim: {error}")),
    };
    tokio::spawn(async move {
        let node = Arc::clone(&api.node);
        let asked = tokio::task::spawn_blocking(move || {
            let mut prompt = prompt;
            let answer = claim_presence::answer(&node, &mut prompt);
            (prompt, answer)
        });
        let signed = match asked.await {
            Ok((prompt, Ok(signer))) => claim_presence::sign(&api.node, prompt, signer)
                .await
                .map_err(|error| error.to_string()),
            Ok((_, Err(why))) => Err(why),
            Err(error) => Err(error.to_string()),
        };
        if let Err(why) = signed {
            (api.log)(&format!(
                "a claim stays held after its presence prompt: {why}"
            ));
        }
    });
}

/// 200 with the version that made the seat a member, or 202 with the handle of the confirmation held for the root
/// key's presence. A held one that came in by the owner's sign-in is asked about on the node's screen (see
/// `claim_presence`); `agency root-sign` signs it as well.
async fn post_confirm(
    State(api): Shared,
    Extension(admitted): Extension<Admitted>,
    Path(raw): Path<String>,
    bytes: Bytes,
) -> Response {
    let result = async {
        let (org, seat) = named(&raw)?;
        let input: ClaimConfirmInput = json_body(&bytes, "claim confirmation")?;
        let confirmed =
            claims::confirm_from_client(&api.node, &org, &seat, &input.pairing_code).await?;
        Ok((org, seat, confirmed))
    };
    match result.await {
        Ok((org, seat, ClientConfirmation::Signed(doc))) => respond(Ok(ClaimConfirmed {
            org,
            seat,
            version: doc.body.version,
        })),
        Ok((org, _, ClientConfirmation::Held(held))) => {
            if is_owners_sign_in(&admitted) {
                ask_on_screen(Arc::clone(&api), &org, &held.pending);
            }
            super::json_response(StatusCode::ACCEPTED, &held)
        }
        Err(error) => respond::<()>(Err(error)),
    }
}

async fn post_reject(State(api): Shared, Path(raw): Path<String>) -> Response {
    let result = async {
        let (org, seat) = named(&raw)?;
        claims::reject(&api.node, &org, &seat).await
    };
    match result.await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => respond::<()>(Err(error)),
    }
}
