//! The routes of an agent's tools (docs/protocol.md, "Agents' tools"; agency#1167), which `agency mcp` calls over
//! loopback for an agent of a team this node runs: file a request, read its own, reply in its thread, and answer a
//! message written to it. They are the owner's routes, since on the node's machine every loopback client is the
//! owner; the agent's name in the path is what the checks of `agency_core::agent_tools` hold each call to.
use super::{json_body, parse_id, respond, ClientApi, Route, Shared};
use agency_core::agent_tools::{self, By};
use agency_core::error::Error;
use agency_core::timeline::intake;
use agency_proto::agent_tools::{AgentClose, AgentMoveTicket, AgentReply, AgentTalkReply, Ask};
use agency_proto::runtime::Decided;
use agency_proto::timeline::{TimelineBatch, BATCH_BYTES};
use agency_proto::Id;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query};
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use std::sync::Arc;

const ASK: &str = "/api/orgs/{org}/teams/{team}/agents/{name}/ask";
const REQUESTS: &str = "/api/orgs/{org}/teams/{team}/agents/{name}/requests";
const REPLY: &str = "/api/orgs/{org}/teams/{team}/agents/{name}/reply";
const TALK_REPLY: &str = "/api/orgs/{org}/teams/{team}/agents/{name}/talk-reply";
const DIRECTORY: &str = "/api/orgs/{org}/teams/{team}/agents/{name}/directory";
const CLOSE: &str = "/api/orgs/{org}/teams/{team}/agents/{name}/close";
const MOVE_TICKET: &str = "/api/orgs/{org}/teams/{team}/agents/{name}/move-ticket";
const AGENT_MESSAGE_ROUTE: &str = "/api/orgs/{org}/teams/{team}/agents/{name}/agent-messages";
const TIMELINE: &str = "/api/orgs/{org}/teams/{team}/agents/{name}/timeline";
const ORG_AGENT_MESSAGES: &str = "/api/orgs/{org}/agent-messages";

/// A request's document is up to 40,000 characters, its explanation's two mocks 60,000 each and its page 200,000, which
/// are up to 4 bytes each in UTF-8: far more than the Client API's 64 KiB.
const ASK_BODY_LIMIT: usize = 2 * 1024 * 1024;

const OWNER_ONLY: &str =
    "only the node's owner, and the agents on its machine, use an agent's tools";
const ORG_OWNER_ONLY: &str = "only the node's owner may read the org's agent messages";

/// The routes below.
pub(super) const ROUTES: &[Route] = &[
    Route::post(ASK).owner_only(OWNER_ONLY).for_local_agents(),
    Route::get(REQUESTS).owner_only(OWNER_ONLY),
    Route::post(REPLY).owner_only(OWNER_ONLY).for_local_agents(),
    Route::post(TALK_REPLY)
        .owner_only(OWNER_ONLY)
        .for_local_agents(),
    Route::get(DIRECTORY).owner_only(OWNER_ONLY),
    Route::post(CLOSE).owner_only(OWNER_ONLY).for_local_agents(),
    Route::post(MOVE_TICKET)
        .owner_only(OWNER_ONLY)
        .for_local_agents(),
    Route::post(AGENT_MESSAGE_ROUTE)
        .owner_only(OWNER_ONLY)
        .for_local_agents(),
    Route::get(AGENT_MESSAGE_ROUTE).owner_only(OWNER_ONLY),
    Route::get(ORG_AGENT_MESSAGES).owner_only(ORG_OWNER_ONLY),
    Route::post(TIMELINE)
        .owner_only(OWNER_ONLY)
        .for_local_agents(),
];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new()
        .route(
            ASK,
            post(post_ask).layer(DefaultBodyLimit::max(ASK_BODY_LIMIT)),
        )
        .route(REQUESTS, get(get_requests))
        .route(REPLY, post(post_reply))
        .route(TALK_REPLY, post(post_talk_reply))
        .route(DIRECTORY, get(get_directory))
        .route(CLOSE, post(post_close))
        .route(MOVE_TICKET, post(post_move_ticket))
        .route(
            AGENT_MESSAGE_ROUTE,
            post(post_agent_message).get(get_agent_messages),
        )
        .route(ORG_AGENT_MESSAGES, get(get_org_agent_messages))
        .route(
            TIMELINE,
            post(post_timeline).layer(DefaultBodyLimit::max(BATCH_BYTES)),
        )
}

async fn post_timeline(
    api: Shared,
    Path((org, team, name)): Path<(String, String, String)>,
    bytes: Bytes,
) -> Response {
    let result = async {
        let (org, team) = team_of(&org, &team)?;
        let batch: TimelineBatch = json_body(&bytes, "batch")?;
        intake::send(&api.node, &org, &team, &name, &By::OwnersMachine, batch).await?;
        Ok(Decided {})
    };
    respond(result.await)
}

async fn post_close(
    api: Shared,
    Path((org, team, name)): Path<(String, String, String)>,
    bytes: Bytes,
) -> Response {
    let result = async {
        let (org, team) = team_of(&org, &team)?;
        let close: AgentClose = json_body(&bytes, "closing")?;
        agent_tools::close(&api.node, &org, &team, &name, &By::OwnersMachine, close).await?;
        Ok(Decided {})
    };
    respond(result.await)
}

async fn post_move_ticket(
    api: Shared,
    Path((org, team, name)): Path<(String, String, String)>,
    bytes: Bytes,
) -> Response {
    let result = async {
        let (org, team) = team_of(&org, &team)?;
        let moved: AgentMoveTicket = json_body(&bytes, "move")?;
        agent_tools::move_ticket(&api.node, &org, &team, &name, &By::OwnersMachine, moved).await?;
        Ok(Decided {})
    };
    respond(result.await)
}

async fn get_directory(
    api: Shared,
    Path((org, team, name)): Path<(String, String, String)>,
) -> Response {
    let result = async {
        let (org, team) = team_of(&org, &team)?;
        agent_tools::directory(&api.node, &org, &team, &name, &By::OwnersMachine).await
    };
    respond(result.await)
}

/// The org and the team of the path, or 404 as for any malformed id.
fn team_of(org: &str, team: &str) -> Result<(Id, Id), Error> {
    Ok((parse_id(org)?, parse_id(team)?))
}

async fn post_ask(
    api: Shared,
    Path((org, team, name)): Path<(String, String, String)>,
    bytes: Bytes,
) -> Response {
    let result = async {
        let (org, team) = team_of(&org, &team)?;
        let ask: Ask = json_body(&bytes, "request")?;
        agent_tools::ask(&api.node, &org, &team, &name, &By::OwnersMachine, ask).await
    };
    respond(result.await)
}

async fn get_requests(
    api: Shared,
    Path((org, team, name)): Path<(String, String, String)>,
) -> Response {
    let result = async {
        let (org, team) = team_of(&org, &team)?;
        agent_tools::inbox(&api.node, &org, &team, &name, &By::OwnersMachine).await
    };
    respond(result.await)
}

async fn post_reply(
    api: Shared,
    Path((org, team, name)): Path<(String, String, String)>,
    bytes: Bytes,
) -> Response {
    let result = async {
        let (org, team) = team_of(&org, &team)?;
        let reply: AgentReply = json_body(&bytes, "reply")?;
        agent_tools::reply(&api.node, &org, &team, &name, &By::OwnersMachine, reply).await?;
        Ok(Decided {})
    };
    respond(result.await)
}

async fn post_talk_reply(
    api: Shared,
    Path((org, team, name)): Path<(String, String, String)>,
    bytes: Bytes,
) -> Response {
    let result = async {
        let (org, team) = team_of(&org, &team)?;
        let reply: AgentTalkReply = json_body(&bytes, "answer")?;
        agent_tools::talk_reply(&api.node, &org, &team, &name, &By::OwnersMachine, reply).await
    };
    respond(result.await)
}

/// An agent message `name` writes to an agent of another team (agency#1373).
async fn post_agent_message(
    api: Shared,
    Path((org, team, name)): Path<(String, String, String)>,
    bytes: Bytes,
) -> Response {
    let result = async {
        let (org, team) = team_of(&org, &team)?;
        let to_send: agent_tools::ToSend = json_body(&bytes, "agent message")?;
        agent_tools::write_agent_message(&api.node, &org, &team, &name, &By::OwnersMachine, to_send)
            .await
    };
    respond(result.await)
}

/// What `name` wrote and took as agent messages, as long as the node keeps them.
async fn get_agent_messages(
    api: Shared,
    Path((org, team, name)): Path<(String, String, String)>,
) -> Response {
    let result = async {
        let (org, team) = team_of(&org, &team)?;
        agent_tools::agent_message_log(&api.node, &org, &team, &name, &By::OwnersMachine).await
    };
    respond(result.await)
}

/// The org's agent messages, gathered on the root's node from the copy of each team (`?limit=`, 1 to 1000, default 100).
async fn get_org_agent_messages(
    api: Shared,
    Path(org): Path<String>,
    Query(query): Query<Vec<(String, String)>>,
) -> Response {
    let result = async {
        let org = parse_id(&org)?;
        let limit = match query.iter().find(|(name, _)| name == "limit") {
            Some((_, raw)) => raw
                .parse::<usize>()
                .map_err(|_| Error::bad_request("limit is a whole number"))?,
            None => agency_core::agent_messages::ORG_COPIES_DEFAULT,
        };
        agency_core::agent_messages::org_copies(&api.node, &org, limit).await
    };
    respond(result.await)
}
