//! The federation routes (`/fed/v1`), checked with account signatures. Each handler parses the request,
//! calls a use case in agency-core, and maps its error kind to an HTTP status. A refusal that looks like
//! "not found" to the caller is logged here with its real reason (see `agency_core::unseen`).
mod agent_calls;
mod own_errors;

use crate::peers::{ACCOUNT, AUDIENCE, DATE, INVITE_CODE, SIGNATURE};
use crate::refusal_log::RefusalLog;
use agency_core::about::read_about;
use agency_core::activity::{hosted_activity, Asked};
use agency_core::convergence::read_convergence;
use agency_core::decisions::{accept_envelope, Accepted};
use agency_core::devices::accept_device_change;
use agency_core::effort::hosted_effort;
use agency_core::evaluation::hosted_evaluation;
use agency_core::funding_read::read_funding;
use agency_core::invites::accept_join;
use agency_core::orgs::{definition_code, read_definition, read_versions, receive_posted};
use agency_core::pending_root::join_answer;
use agency_core::read_auth::ReadAuth;
use agency_core::request_talk::hosted_talk;
use agency_core::routes;
use agency_core::tickets::hosted_tickets;
use agency_core::timeline::serve::hosted_timelines;
use agency_core::unseen;
use agency_core::usage::hosted_usage;
use agency_core::views::hosted_view;
use agency_core::{Error, ErrorKind, Node};
use agency_proto::org::SignedOrg;
use agency_proto::root_change::RootAnswer;
use agency_proto::{DeviceChange, Envelope, Id, JoinRequest, Signed};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;

/// What the federation routes share: the node, and the log of refusals.
pub struct Fed {
    node: Arc<Node>,
    refusals: RefusalLog,
}

type Shared = State<Arc<Fed>>;

const BODY_LIMIT: usize = 256 * 1024;
/// The body limit of a pushed definition: the largest version the root's node signs (`orgs::MAX_VERSION_BYTES`) and
/// room for its signature and the JSON around it, so that every version the root's node signs can be pushed. Every
/// other federation route keeps `BODY_LIMIT`.
const DEFINITION_BODY_LIMIT: usize = agency_core::orgs::MAX_VERSION_BYTES + 64 * 1024;

pub fn status_of(kind: ErrorKind) -> StatusCode {
    match kind {
        ErrorKind::BadRequest => StatusCode::BAD_REQUEST,
        ErrorKind::Unauthorized => StatusCode::UNAUTHORIZED,
        ErrorKind::Forbidden => StatusCode::FORBIDDEN,
        ErrorKind::NotFound => StatusCode::NOT_FOUND,
        ErrorKind::Conflict => StatusCode::CONFLICT,
        ErrorKind::Gone => StatusCode::GONE,
        ErrorKind::TooMany => StatusCode::TOO_MANY_REQUESTS,
        ErrorKind::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        ErrorKind::Internal => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// The answer to a federation request. A hidden refusal's reason goes to the node's log, never to the
/// caller; the path is logged without its query, which may hold an invite code.
fn respond<T: Serialize>(
    fed: &Fed,
    method: &Method,
    uri: &Uri,
    result: Result<T, Error>,
) -> Response {
    if let Err(Error {
        reason: Some(reason),
        ..
    }) = &result
    {
        fed.refusals.refused(method.as_str(), uri.path(), reason);
    }
    match result {
        Ok(body) => Json(body).into_response(),
        Err(error) => {
            let is_busy = error.kind == ErrorKind::Unavailable;
            let retry_after = error.retry_after;
            let mut response = (status_of(error.kind), Json(body_of(&error))).into_response();
            // A node that cannot take it now (a command holds the org's versions): the asker tries again soon.
            if is_busy {
                response.headers_mut().insert(
                    axum::http::header::RETRY_AFTER,
                    axum::http::HeaderValue::from_static("2"),
                );
            }
            if let Some(seconds) = retry_after {
                response.headers_mut().insert(
                    axum::http::header::RETRY_AFTER,
                    axum::http::HeaderValue::from(seconds),
                );
            }
            response
        }
    }
}

/// A malformed id in the path is reported like a missing one.
fn parse_id(raw: &str) -> Result<Id, Error> {
    Id::parse(raw).map_err(|_| unseen::refused("a malformed id in the path"))
}

fn parse_body<T: DeserializeOwned>(bytes: &Bytes) -> Result<T, Error> {
    serde_json::from_slice(bytes).map_err(|_| Error::bad_request("malformed body"))
}

fn read_auth(headers: &HeaderMap) -> ReadAuth {
    let header = |name: &str| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_owned()
    };
    ReadAuth {
        account: header(ACCOUNT),
        date: header(DATE),
        signature: header(SIGNATURE),
        // Present means the signature claims to cover it: a value that is no node id is checked, and refused.
        audience: headers
            .get(AUDIENCE)
            .map(|value| value.to_str().unwrap_or("").to_owned()),
    }
}

/// An org definition, for a member's signed read or an open invite code.
async fn get_definition(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path(org): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let result = parse_id(&org).and_then(|org| {
        read_definition(
            &fed.node,
            &org,
            definition_code(
                &fed.node,
                headers
                    .get(INVITE_CODE)
                    .and_then(|value| value.to_str().ok()),
                query.get("code").map(String::as_str),
            ),
            &read_auth(&headers),
            uri.path(),
        )
    });
    respond(&fed, &method, &uri, result)
}

/// What this node says about itself, for a member's signed read of the org: a stranger learns nothing, not
/// even the node's version.
async fn get_about(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path(org): Path<String>,
    headers: HeaderMap,
) -> Response {
    let result = parse_id(&org).and_then(|org| {
        let path = routes::about(&org);
        read_about(&fed.node, &org, &read_auth(&headers), &path)
    });
    respond(&fed, &method, &uri, result)
}

/// Which version of the org's definition this node holds, and its teams' state, for a member's signed read of the
/// org: a stranger learns nothing.
async fn get_convergence(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path(org): Path<String>,
    headers: HeaderMap,
) -> Response {
    let result = match parse_id(&org) {
        Ok(org) => {
            let path = routes::convergence(&org);
            read_convergence(&fed.node, &org, &read_auth(&headers), &path).await
        }
        Err(error) => Err(error),
    };
    respond(&fed, &method, &uri, result)
}

/// This node's funding, for a signed read by a member of the org that the owner lists in
/// `federation.fundingReaders`; everyone else gets the stranger's answer.
async fn get_funding(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path(org): Path<String>,
    headers: HeaderMap,
) -> Response {
    let result = parse_id(&org).and_then(|org| read_funding(&fed.node, &org, &read_auth(&headers)));
    respond(&fed, &method, &uri, result)
}

/// The versions of an org definition after `after`, for a member's signed read of the path with its
/// query, so a node that missed versions can take them in order.
async fn get_versions(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path(org): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let result = parse_id(&org).and_then(|org| {
        let after = query
            .get("after")
            .and_then(|raw| raw.parse::<u64>().ok())
            .ok_or_else(|| Error::bad_request("after must be a version number"))?;
        let path = routes::versions(&org, after);
        read_versions(&fed.node, &org, after, &read_auth(&headers), &path)
    });
    respond(&fed, &method, &uri, result)
}

async fn post_definition(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path(org): Path<String>,
    bytes: Bytes,
) -> Response {
    let result = async {
        let org = parse_id(&org)?;
        let doc: SignedOrg = parse_body(&bytes)?;
        if doc.body.org != org {
            return Err(Error::bad_request("the definition is for another org"));
        }
        receive_posted(&fed.node, doc).await
    };
    let result = result.await.map(|()| json!({ "accepted": true }));
    respond(&fed, &method, &uri, result)
}

/// A version a unit's key signed, for the root's node to mark and send out (agency#684): answered with the marked
/// version, or (`202`) with the handle of a version of an agent's key that the owner must sign. The signature is checked before anything else and before the lock, so a version no delegation signed is
/// refused as an unknown org is.
async fn post_unit_version(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path(org): Path<String>,
    bytes: Bytes,
) -> Response {
    let result = (|| {
        let org = parse_id(&org)?;
        let doc: SignedOrg = parse_body(&bytes)?;
        agency_core::unit_versions::mark(&fed.node, &org, doc)
    })();
    respond_root(&fed, &method, &uri, result)
}

async fn post_join(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path(org): Path<String>,
    bytes: Bytes,
) -> Response {
    let result = async {
        let org = parse_id(&org)?;
        let signed: Signed<JoinRequest> = parse_body(&bytes)?;
        accept_join(&fed.node, &org, signed).await
    };
    respond_root(&fed, &method, &uri, result.await)
}

/// A join the root's node holds for its owner, asked for by the joiner with its handle: `202` while it
/// waits, the signed version once signed, and 404 for anything else.
async fn get_held_join(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path((org, pending)): Path<(String, String)>,
) -> Response {
    let result = parse_id(&org).and_then(|org| join_answer(&fed.node, &org, &pending));
    respond_root(&fed, &method, &uri, result)
}

/// The root's answer: the version it signed (`200`), or the change it holds (`202 Accepted`).
fn respond_root(
    fed: &Fed,
    method: &Method,
    uri: &Uri,
    result: Result<RootAnswer, Error>,
) -> Response {
    match result {
        Ok(RootAnswer::Signed(doc)) => respond(fed, method, uri, Ok(*doc)),
        Ok(RootAnswer::Pending(pending)) => (StatusCode::ACCEPTED, Json(pending)).into_response(),
        Err(error) => respond::<()>(fed, method, uri, Err(error)),
    }
}

/// On the root key's node: a device change signed by the person, answered with the version it wrote.
async fn post_device_change(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path(org): Path<String>,
    bytes: Bytes,
) -> Response {
    let result = async {
        let org = parse_id(&org)?;
        let signed: Signed<DeviceChange> = parse_body(&bytes)?;
        accept_device_change(&fed.node, &org, signed, unseen::Asker::Federation).await
    };
    respond_root(&fed, &method, &uri, result.await)
}

/// The TeamView of a team on this node, for a signed read by a member of its org.
async fn get_view(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path((org, team)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let result = async {
        let (org, team) = (parse_id(&org)?, parse_id(&team)?);
        hosted_view(&fed.node, &org, &team, &read_auth(&headers), uri.path()).await
    };
    // Authenticated and shown to be a member first: only then is a tag compared, so a tag tells nothing to a stranger.
    match result.await {
        Ok(view) => {
            let tag = view.tag();
            let etag = format!("\"{tag}\"");
            let Ok(etag) = HeaderValue::from_str(&etag) else {
                return respond(&fed, &method, &uri, Ok(view));
            };
            if holds_tag(&headers, &tag) {
                return (
                    StatusCode::NOT_MODIFIED,
                    [
                        (header::ETAG, etag),
                        (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
                    ],
                )
                    .into_response();
            }
            let mut response = respond(&fed, &method, &uri, Ok(view));
            response.headers_mut().insert(header::ETAG, etag);
            response
        }
        Err(error) => respond::<()>(&fed, &method, &uri, Err(error)),
    }
}

/// Whether the request's `If-None-Match` names `tag`: one of its comma-separated entity tags, with or without quotes
/// or a weak mark, equals it. `*` is not taken for a match: the reader sends a tag it holds.
fn holds_tag(headers: &HeaderMap, tag: &str) -> bool {
    headers
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| {
            value.split(',').any(|one| {
                let one = one.trim();
                let one = one.strip_prefix("W/").unwrap_or(one);
                one.trim_matches('"') == tag
            })
        })
}

/// The token usage of a team on this node, for a signed read by a member of its org. The signature
/// covers the path with its `days` query.
async fn get_usage(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path((org, team)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let result = async {
        let (org, team) = (parse_id(&org)?, parse_id(&team)?);
        let days = query
            .get("days")
            .and_then(|raw| raw.parse::<u32>().ok())
            .ok_or_else(|| Error::bad_request("days must be a number"))?;
        hosted_usage(&fed.node, &org, &team, days, &read_auth(&headers)).await
    };
    respond(&fed, &method, &uri, result.await)
}

/// The requests of a team on this node that the reader is in talk about, on the team's turn, for a signed read.
async fn get_requests_in_talk(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path((org, team)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let result = async {
        let (org, team) = (parse_id(&org)?, parse_id(&team)?);
        hosted_talk(&fed.node, &org, &team, &read_auth(&headers), uri.path()).await
    };
    respond(&fed, &method, &uri, result.await)
}

/// The activity of a team on this node, for a signed read by a member of its org. The signature covers
/// the path with its `since` and `limit` query.
async fn get_activity(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path((org, team)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let result = async {
        let (org, team) = (parse_id(&org)?, parse_id(&team)?);
        let received = uri
            .path_and_query()
            .map_or_else(|| uri.path(), |one| one.as_str());
        let asked = Asked {
            since: query.get("since").map(String::as_str),
            limit: query.get("limit").map(String::as_str),
            received,
        };
        hosted_activity(&fed.node, &org, &team, &asked, &read_auth(&headers)).await
    };
    respond(&fed, &method, &uri, result.await)
}

/// The delivery evaluation of a team on this node, for a signed read by a member of its org. The
/// signature covers the path with its `days` query.
async fn get_evaluation(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path((org, team)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let result = async {
        let (org, team) = (parse_id(&org)?, parse_id(&team)?);
        let days = query
            .get("days")
            .and_then(|raw| raw.parse::<u32>().ok())
            .ok_or_else(|| Error::bad_request("days must be a number"))?;
        hosted_evaluation(&fed.node, &org, &team, days, &read_auth(&headers)).await
    };
    respond(&fed, &method, &uri, result.await)
}

/// The tickets of a team on this node, for a signed read by a member of its org. The signature covers the
/// path, which has no query.
async fn get_tickets(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path((org, team)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let result = async {
        let (org, team) = (parse_id(&org)?, parse_id(&team)?);
        hosted_tickets(&fed.node, &org, &team, &read_auth(&headers)).await
    };
    respond(&fed, &method, &uri, result.await)
}

async fn get_timelines(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path((org, team)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let result = async {
        let (org, team) = (parse_id(&org)?, parse_id(&team)?);
        hosted_timelines(&fed.node, &org, &team, &read_auth(&headers)).await
    };
    respond(&fed, &method, &uri, result.await)
}

/// The effort of a team on this node, for a signed read by a member of its org. The signature covers the
/// path with its `days` query.
async fn get_effort(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path((org, team)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let result = async {
        let (org, team) = (parse_id(&org)?, parse_id(&team)?);
        let days = query
            .get("days")
            .and_then(|raw| raw.parse::<u32>().ok())
            .ok_or_else(|| Error::bad_request("days must be a number"))?;
        hosted_effort(&fed.node, &org, &team, days, &read_auth(&headers)).await
    };
    respond(&fed, &method, &uri, result.await)
}

async fn post_envelope(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path((org, team)): Path<(String, String)>,
    bytes: Bytes,
) -> Response {
    let result = async {
        let (org, team) = (parse_id(&org)?, parse_id(&team)?);
        let signed: Signed<Envelope> = parse_body(&bytes)?;
        let node = fed.node.clone();
        to_its_end(async move { accept_envelope(&node, &org, &team, signed).await }).await
    };
    let result = result.await.map(|accepted| match accepted {
        Accepted::Applied => json!({ "applied": true }),
        Accepted::Duplicate => json!({ "duplicate": true }),
    });
    respond(&fed, &method, &uri, result)
}

/// A member's message to an agent of a team on this node, from the member's home node: checked by the team's node
/// before its runtime sees a word (`conversations::accept_message`), refused like an unknown team until its signature is.
async fn post_message(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path((org, team)): Path<(String, String)>,
    bytes: Bytes,
) -> Response {
    let result = async {
        let (org, team) = (parse_id(&org)?, parse_id(&team)?);
        let signed: Signed<agency_proto::Message> = parse_body(&bytes)?;
        let node = fed.node.clone();
        to_its_end(async move {
            let asker = unseen::Asker::Federation;
            agency_core::conversations::accept_message(&node, &org, &team, signed, asker).await
        })
        .await
    };
    let result = result.await.map(|accepted| match accepted {
        Accepted::Applied => json!({ "taken": true }),
        Accepted::Duplicate => json!({ "duplicate": true }),
    });
    respond(&fed, &method, &uri, result)
}

/// The node's sentence, and its code beside it when the refusal has one of its own.
fn body_of(error: &Error) -> serde_json::Value {
    match error.code {
        Some(code) => json!({ "error": error.message, "code": code.as_str() }),
        None => json!({ "error": error.message }),
    }
}

/// Runs `work` in a task of its own and waits for it. A sender that gives up and closes the connection drops the handler
/// that waits, never the work: what was begun with a team's runtime is settled, and a copy is told how it ended.
async fn to_its_end<T: Send + 'static>(
    work: impl std::future::Future<Output = Result<T, Error>> + Send + 'static,
) -> Result<T, Error> {
    tokio::spawn(work)
        .await
        .unwrap_or_else(|_| Err(Error::internal("the work ended before its answer")))
}

fn parse_envelope_id(raw: &str) -> Result<agency_proto::EnvelopeId, Error> {
    agency_proto::EnvelopeId::try_from(raw.to_owned())
        .map_err(|_| unseen::refused("a malformed id in the path"))
}

/// The notice of an agent message for an agent of a team on this node (agency#1373): a POST with no body, signed as a
/// read is, by a member or a node account of the org. The node reads the message back from the node the definition
/// places the sender's team on before its runtime sees a word (`agent_messages::accept_notice`).
async fn post_agent_notice(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path((org, team, from_team, id)): Path<(String, String, String, String)>,
    headers: HeaderMap,
) -> Response {
    let result = async {
        let (org, team, from_team) = (parse_id(&org)?, parse_id(&team)?, parse_id(&from_team)?);
        let id = parse_envelope_id(&id)?;
        agency_core::agent_messages::accept_notice(
            &fed.node,
            &org,
            &team,
            &from_team,
            &id,
            &read_auth(&headers),
        )
        .await
    };
    let result = result.await.map(|accepted| match accepted {
        Accepted::Applied => json!({ "taken": true }),
        Accepted::Duplicate => json!({ "duplicate": true }),
    });
    respond(&fed, &method, &uri, result)
}

/// An agent message an agent of a team on this node wrote, read back by the node that was told of it.
async fn get_agent_message(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path((org, team, id)): Path<(String, String, String)>,
    headers: HeaderMap,
) -> Response {
    let result = (|| {
        let (org, team) = (parse_id(&org)?, parse_id(&team)?);
        let id = parse_envelope_id(&id)?;
        agency_core::agent_messages::read_back(&fed.node, &org, &team, &id, &read_auth(&headers))
    })();
    respond(&fed, &method, &uri, result)
}

/// The copy of the agent messages the agents of a team on this node wrote and took, read by the org's root account only.
async fn get_agent_message_copies(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path((org, team)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let result = (|| {
        let (org, team) = (parse_id(&org)?, parse_id(&team)?);
        agency_core::agent_messages::read_copies(&fed.node, &org, &team, &read_auth(&headers))
    })();
    respond(&fed, &method, &uri, result)
}

/// A member's own conversation entries of a team on this node, for their home node: a signed read whose signature covers
/// the path with its `after` and `limit`.
async fn get_conversations(
    State(fed): Shared,
    method: Method,
    uri: Uri,
    Path((org, team)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let result = (|| {
        let (org, team) = (parse_id(&org)?, parse_id(&team)?);
        let received = uri
            .path_and_query()
            .map_or_else(|| uri.path(), |one| one.as_str());
        let asked = agency_core::conversations::FeedAsked {
            after: query.get("after").map(String::as_str),
            limit: query.get("limit").map(String::as_str),
            received,
        };
        agency_core::conversations::member_feed(
            &fed.node,
            &org,
            &team,
            &asked,
            &read_auth(&headers),
        )
    })();
    respond(&fed, &method, &uri, result)
}

/// The federation routes, logging hidden refusals to the node's standard error.
pub fn router(node: Arc<Node>) -> Router {
    router_with_log(node, RefusalLog::to_stderr())
}

/// The federation routes, logging hidden refusals to `refusals`.
pub fn router_with_log(node: Arc<Node>, refusals: RefusalLog) -> Router {
    Router::new()
        .route(
            "/fed/v1/orgs/{org}/definition",
            get(get_definition)
                .post(post_definition)
                .layer(DefaultBodyLimit::max(DEFINITION_BODY_LIMIT)),
        )
        .route(
            "/fed/v1/orgs/{org}/unit-versions",
            post(post_unit_version).layer(DefaultBodyLimit::max(
                agency_core::unit_versions::MAX_MARKED_BYTES + 64 * 1024,
            )),
        )
        .route("/fed/v1/orgs/{org}/about", get(get_about))
        .route("/fed/v1/orgs/{org}/funding", get(get_funding))
        .route("/fed/v1/orgs/{org}/convergence", get(get_convergence))
        .route("/fed/v1/orgs/{org}/versions", get(get_versions))
        .route("/fed/v1/orgs/{org}/join", post(post_join))
        .route("/fed/v1/orgs/{org}/joins/{pending}", get(get_held_join))
        .route("/fed/v1/orgs/{org}/devices", post(post_device_change))
        .route("/fed/v1/teams/{org}/{team}/view", get(get_view))
        .route(
            "/fed/v1/teams/{org}/{team}/requests-in-talk",
            get(get_requests_in_talk),
        )
        .route("/fed/v1/teams/{org}/{team}/usage", get(get_usage))
        .route("/fed/v1/teams/{org}/{team}/activity", get(get_activity))
        .route("/fed/v1/teams/{org}/{team}/evaluation", get(get_evaluation))
        .route("/fed/v1/teams/{org}/{team}/effort", get(get_effort))
        .route("/fed/v1/teams/{org}/{team}/tickets", get(get_tickets))
        .route("/fed/v1/teams/{org}/{team}/timelines", get(get_timelines))
        .route("/fed/v1/teams/{org}/{team}/envelopes", post(post_envelope))
        .route("/fed/v1/teams/{org}/{team}/messages", post(post_message))
        .route(
            "/fed/v1/teams/{org}/{team}/agent-notices/{from_team}/{id}",
            post(post_agent_notice),
        )
        .route(
            "/fed/v1/teams/{org}/{team}/agent-messages/{id}",
            get(get_agent_message),
        )
        .route(
            "/fed/v1/teams/{org}/{team}/agent-message-copies",
            get(get_agent_message_copies),
        )
        .route(
            "/fed/v1/teams/{org}/{team}/conversations",
            get(get_conversations),
        )
        .layer(axum::middleware::from_fn(own_errors::answered))
        // Merged after that layer: an agent's command is their only caller, and a panic breaks its connection off.
        .merge(agent_calls::routes())
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .with_state(Arc::new(Fed { node, refusals }))
}
