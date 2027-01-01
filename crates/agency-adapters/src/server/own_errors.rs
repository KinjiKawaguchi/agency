//! Every 5xx of a federation route holds `{ "error": <text> }` (docs/protocol.md, "Refusals of a federation route"):
//! that is how another node tells this node's own failure from that of a proxy in front of it. The routes write it
//! themselves (`respond`). What the HTTP library answers on its own, as plain text, is given the same shape here, and so
//! is a route that panics, which would break the connection off with no answer.
//!
//! The routes an agent calls with its key are left out: no node asks them, and there a broken connection says what is
//! true. The command cannot know whether the node kept the message, and a 500 would read as a refusal, after which the
//! agent writes it again.
use axum::extract::Request;
use axum::http::header::CONTENT_TYPE;
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use futures_util::FutureExt;
use serde_json::json;
use std::panic::AssertUnwindSafe;

const FAILED: &str = "the node failed to answer";

/// The answer of the federation routes, each of its 5xx in the node's own words. The panic itself is in the node's
/// standard error, as any panic is.
pub(super) async fn answered(request: Request, next: Next) -> Response {
    let answer = AssertUnwindSafe(next.run(request)).catch_unwind().await;
    in_own_words(answer.unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()))
}

/// `response`, with a node's refusal as its body when it is a 5xx that holds none. The headers of the answer it
/// replaces are not kept: what the library or a panic answers has none that the asking node reads.
fn in_own_words(response: Response) -> Response {
    let is_json = response
        .headers()
        .get(CONTENT_TYPE)
        .is_some_and(|kind| kind.as_bytes().starts_with(b"application/json"));
    if !response.status().is_server_error() || is_json {
        return response;
    }
    (response.status(), Json(json!({ "error": FAILED }))).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::status_of;
    use agency_core::{Error, ErrorKind};
    use axum::body::to_bytes;

    async fn told(response: Response) -> (StatusCode, String) {
        let status = response.status();
        let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
        (status, String::from_utf8(bytes.to_vec()).unwrap())
    }

    fn refusal(kind: ErrorKind) -> Response {
        let error = Error::new(kind, "the disk is full");
        (status_of(kind), Json(json!({ "error": error.message }))).into_response()
    }

    #[tokio::test]
    async fn a_5xx_with_no_words_gets_the_node_s() {
        let bare = [
            StatusCode::INTERNAL_SERVER_ERROR.into_response(),
            (StatusCode::INTERNAL_SERVER_ERROR, "no such parameter").into_response(),
            StatusCode::GATEWAY_TIMEOUT.into_response(),
        ];
        for response in bare {
            let status = response.status();
            assert_eq!(
                told(in_own_words(response)).await,
                (status, json!({ "error": FAILED }).to_string())
            );
        }
    }

    #[tokio::test]
    async fn what_a_route_said_stays_as_it_is() {
        for kind in [ErrorKind::Internal, ErrorKind::Unavailable] {
            let (_, said) = told(in_own_words(refusal(kind))).await;
            assert_eq!(said, json!({ "error": "the disk is full" }).to_string());
        }
    }

    #[tokio::test]
    async fn an_answer_that_is_no_5xx_stays_as_it_is() {
        for status in [StatusCode::OK, StatusCode::PAYLOAD_TOO_LARGE] {
            let (kept, said) = told(in_own_words((status, "plain").into_response())).await;
            assert_eq!((kept, said.as_str()), (status, "plain"));
        }
    }
}
