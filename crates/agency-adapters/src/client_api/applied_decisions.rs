//! The route of a team's decision record (docs/protocol.md, "The decision record"). The owner's alone: it names the
//! member and the device of every decision a team applied, and, when the node keeps them, what was said. It answers
//! what `agency decisions --json` prints, from the same function (`agency_core::applied_decisions`).
use super::{parse_id, refuse, respond, ClientApi, Route, Shared};
use agency_core::applied_decisions::{applied_decisions, RecordQuery};
use agency_proto::applied_decisions::{DEFAULT_LIMIT, MOST_LIMIT};
use agency_proto::{clock, EnvelopeId};
use axum::extract::{Path, Query};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use std::collections::HashMap;
use std::sync::Arc;

const APPLIED: &str = "/api/orgs/{org}/teams/{team}/applied-decisions";

/// The routes below.
pub(super) const ROUTES: &[Route] =
    &[Route::get(APPLIED).owner_only("only the node's owner may read a team's decision record")];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new().route(APPLIED, get(get_applied))
}

/// The lines kept for a team this node runs, oldest first: those applied at or after `since` (RFC 3339), after the
/// one with the id `after`, at most `limit` (1 to 1,000, default 200); `more` says the answer was cut.
async fn get_applied(
    api: Shared,
    Path((org, team)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let asked = match asked(&query) {
        Ok(asked) => asked,
        Err(message) => return refuse(StatusCode::BAD_REQUEST, message),
    };
    let result = parse_id(&org)
        .and_then(|org| parse_id(&team).map(|team| (org, team)))
        .and_then(|(org, team)| applied_decisions(&api.node, &org, &team, &asked));
    respond(result)
}

/// What the query string asks for, or why it is refused.
fn asked(query: &HashMap<String, String>) -> Result<RecordQuery, &'static str> {
    let since = match query.get("since") {
        None => None,
        Some(raw) => Some(
            clock::parse(raw)
                .ok_or("since must be an RFC 3339 time, such as 2026-11-01T00:00:00Z")?,
        ),
    };
    let after = match query.get("after") {
        None => None,
        Some(raw) => Some(
            EnvelopeId::try_from(raw.clone()).map_err(|_| "after must be the id of a decision")?,
        ),
    };
    let limit = match query.get("limit") {
        None => DEFAULT_LIMIT,
        Some(raw) => raw
            .parse::<usize>()
            .ok()
            .filter(|limit| (1..=MOST_LIMIT).contains(limit))
            .ok_or("limit must be a number from 1 to 1000")?,
    };
    Ok(RecordQuery {
        since,
        after,
        limit,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect()
    }

    #[test]
    fn a_read_that_asks_for_nothing_gets_every_line_up_to_the_default_limit() {
        let asked = asked(&query(&[])).unwrap();
        assert!(asked.since.is_none() && asked.after.is_none());
        assert_eq!(asked.limit, DEFAULT_LIMIT);
        assert_eq!((DEFAULT_LIMIT, MOST_LIMIT), (200, 1000));
    }

    #[test]
    fn the_limit_is_one_to_the_most_and_the_rest_is_refused() {
        assert_eq!(asked(&query(&[("limit", "1")])).unwrap().limit, 1);
        assert_eq!(
            asked(&query(&[("limit", "1000")])).unwrap().limit,
            MOST_LIMIT
        );
        for bad in ["0", "1001", "-1", "x", ""] {
            assert!(asked(&query(&[("limit", bad)])).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn since_is_a_time_and_after_is_an_envelope_id() {
        assert!(asked(&query(&[("since", "2026-11-01T00:00:00Z")]))
            .unwrap()
            .since
            .is_some());
        assert!(asked(&query(&[("since", "yesterday")])).is_err());
        let id = "00112233445566778899aabbccddeeff";
        assert!(asked(&query(&[("after", id)])).unwrap().after.is_some());
        assert!(asked(&query(&[("after", "r-1")])).is_err());
    }
}
