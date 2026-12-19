//! The route of a request page's libraries (docs/protocol.md, "Request pages"): `GET /api/page-libs?url=<address>`,
//! where the home node serves the bytes of a library of the list (`page_libraries`), so that no client reaches a
//! library's CDN. A guest reaches it too: a page in a request addressed to it names the same libraries.
//!
//! The node's origin is the app's, so a library is never served as something the app's own pages could load: it is
//! `application/octet-stream`, not sniffed, a download, sandboxed if opened, and for this origin's reads alone. The
//! client reads the bytes with its own session and gives them to the page; the page's frame asks no one.
use super::{caller_of, refuse, Admitted, ClientApi, Route, Shared};
use crate::page_libraries::NotServed;
use agency_core::guests::Caller;
use agency_proto::client::GuestRef;
use axum::extract::{Query, State};
use axum::http::{HeaderName, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Router};
use std::collections::HashMap;
use std::sync::Arc;

/// The routes below.
pub(super) const ROUTES: &[Route] = &[Route::get("/api/page-libs").for_guests()];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new().route(ROUTES[0].path, get(get_library))
}

/// The headers of a library's bytes, which keep them from being run, drawn or framed on the node's origin.
pub const LIBRARY_HEADERS: [(&str, &str); 6] = [
    ("content-type", "application/octet-stream"),
    ("x-content-type-options", "nosniff"),
    ("content-security-policy", "sandbox"),
    ("content-disposition", "attachment"),
    ("cross-origin-resource-policy", "same-origin"),
    ("cache-control", "no-store"),
];

async fn get_library(
    State(api): Shared,
    Extension(admitted): Extension<Admitted>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let Some(address) = query.get("url") else {
        return refuse(StatusCode::BAD_REQUEST, "url is missing");
    };
    let caller = caller_of(&admitted);
    // The node's owner reads every view of the node and is not asked which page names a library. A guest has the node
    // fetch only a library that a page of its own view names.
    let served = match &caller {
        Caller::Guest(guest) => {
            let node = &api.node;
            let of = GuestRef {
                org: guest.org.clone(),
                member: guest.member.clone(),
            };
            api.page_libraries
                .serve_named(&of, address, |library| async move {
                    agency_core::guest_reads::names_library(node, guest, &library).await
                })
                .await
        }
        Caller::Owner => {
            let account = caller.account(&api.node).to_string();
            api.page_libraries.serve(&account, address).await
        }
    };
    match served {
        Ok(served) => library_response(served.bytes),
        Err(refused) => refuse(status_of(&refused), &refused.sentence()),
    }
}

/// A library's bytes under `LIBRARY_HEADERS`.
fn library_response(bytes: Vec<u8>) -> Response {
    let headers = LIBRARY_HEADERS.map(|(name, value)| (HeaderName::from_static(name), value));
    (StatusCode::OK, headers, bytes).into_response()
}

fn status_of(refused: &NotServed) -> StatusCode {
    match refused {
        NotServed::NotListed(_) => StatusCode::BAD_REQUEST,
        NotServed::TooMany => StatusCode::TOO_MANY_REQUESTS,
        NotServed::NotFound | NotServed::NotNamed => StatusCode::NOT_FOUND,
        NotServed::TooLarge | NotServed::Changed | NotServed::Unavailable => {
            StatusCode::BAD_GATEWAY
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_library_is_served_as_bytes_that_the_nodes_origin_never_runs_draws_or_frames() {
        let response = library_response(b"window.Lib = 1".to_vec());
        assert_eq!(response.status(), StatusCode::OK);
        let headers: Vec<(String, String)> = response
            .headers()
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_str().unwrap().to_owned()))
            .collect();
        let expected: Vec<(String, String)> = [
            ("content-type", "application/octet-stream"),
            ("x-content-type-options", "nosniff"),
            ("content-security-policy", "sandbox"),
            ("content-disposition", "attachment"),
            ("cross-origin-resource-policy", "same-origin"),
            ("cache-control", "no-store"),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect();
        assert_eq!(headers, expected);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(&body[..], b"window.Lib = 1");
    }

    #[test]
    fn every_refusal_has_its_status() {
        assert_eq!(
            status_of(&NotServed::NotListed("x".into())),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            status_of(&NotServed::TooMany),
            StatusCode::TOO_MANY_REQUESTS
        );
        assert_eq!(status_of(&NotServed::NotFound), StatusCode::NOT_FOUND);
        assert_eq!(status_of(&NotServed::NotNamed), StatusCode::NOT_FOUND);
        for refused in [
            NotServed::TooLarge,
            NotServed::Changed,
            NotServed::Unavailable,
        ] {
            assert_eq!(status_of(&refused), StatusCode::BAD_GATEWAY);
        }
    }
}
