//! The agent's own tools for the holder of an agent key (docs/protocol.md, "Agent keys"; agency#1167):
//! `/fed/v1/teams/{org}/{team}/agents/{name}/…`. Each call is admitted by `agent_keys::admit` (the signature over the
//! exact target and body, the grant, the time, a copy, the path, the rate) before anything else runs, then calls the
//! same `agent_tools` function as the loopback route, held to an agent of the team (`By::AgentKey`). Nothing here can
//! be the owner: the owner's routes are the Client API's, and the org's numbers tools are not offered.
use super::{parse_id, respond, Shared};
use agency_core::agent_keys::{admit, Call, CallAuth};
use agency_core::agent_tools::{self, By, ToSend};
use agency_core::timeline::intake;
use agency_core::{Error, Node};
use agency_proto::agent_call::{AUDIENCE_HEADER, DATE_HEADER, KEY_HEADER, SIGNATURE_HEADER};
use agency_proto::agent_tools::{AgentClose, AgentMoveTicket, AgentReply, AgentTalkReply, Ask};
use agency_proto::runtime::Decided;
use agency_proto::timeline::TimelineBatch;
use agency_proto::Id;
use axum::body::Bytes;
use axum::extract::{ConnectInfo, OriginalUri, Path, Request, State};
use axum::http::{HeaderMap, Method};
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

/// The routes, under `/fed/v1/teams/{org}/{team}/agents/{name}/`.
pub const ASK: &str = "/fed/v1/teams/{org}/{team}/agents/{name}/ask";
pub const REQUESTS: &str = "/fed/v1/teams/{org}/{team}/agents/{name}/requests";
pub const REPLY: &str = "/fed/v1/teams/{org}/{team}/agents/{name}/reply";
pub const CLOSE: &str = "/fed/v1/teams/{org}/{team}/agents/{name}/close";
pub const MOVE_TICKET: &str = "/fed/v1/teams/{org}/{team}/agents/{name}/move-ticket";
pub const TALK_REPLY: &str = "/fed/v1/teams/{org}/{team}/agents/{name}/talk-reply";
pub const DIRECTORY: &str = "/fed/v1/teams/{org}/{team}/agents/{name}/directory";
pub const ORG_VERSION: &str = "/fed/v1/teams/{org}/{team}/agents/{name}/org-version";
pub const AGENT_MESSAGES_ROUTE: &str = "/fed/v1/teams/{org}/{team}/agents/{name}/agent-messages";
pub const TIMELINE: &str = "/fed/v1/teams/{org}/{team}/agents/{name}/timeline";

/// The most a call's body holds: a request's document is up to 40,000 characters. A larger body is refused before it
/// is hashed.
const BODY_LIMIT: usize = 256 * 1024;

/// Which tool a call is for.
#[derive(Clone, Copy)]
enum Tool {
    Ask,
    Requests,
    Reply,
    Close,
    MoveTicket,
    TalkReply,
    Directory,
    OrgVersion,
    WriteAgentMessage,
    AgentMessages,
    Timeline,
}

pub(super) fn routes() -> Router<Arc<super::Fed>> {
    Router::new()
        .route(ASK, post(ask))
        .route(REQUESTS, get(requests))
        .route(REPLY, post(reply))
        .route(CLOSE, post(close))
        .route(MOVE_TICKET, post(move_ticket))
        .route(TALK_REPLY, post(talk_reply))
        .route(DIRECTORY, get(directory))
        .route(ORG_VERSION, get(org_version))
        .route(
            AGENT_MESSAGES_ROUTE,
            post(write_agent_message).get(agent_messages),
        )
        .route(TIMELINE, post(timeline))
}

async fn timeline(fed: Shared, path: AgentPath, request: Request) -> Response {
    call(fed, path, request, Tool::Timeline).await
}

type AgentPath = Path<(String, String, String)>;

async fn ask(fed: Shared, path: AgentPath, request: Request) -> Response {
    call(fed, path, request, Tool::Ask).await
}

async fn requests(fed: Shared, path: AgentPath, request: Request) -> Response {
    call(fed, path, request, Tool::Requests).await
}

async fn reply(fed: Shared, path: AgentPath, request: Request) -> Response {
    call(fed, path, request, Tool::Reply).await
}

async fn close(fed: Shared, path: AgentPath, request: Request) -> Response {
    call(fed, path, request, Tool::Close).await
}

async fn move_ticket(fed: Shared, path: AgentPath, request: Request) -> Response {
    call(fed, path, request, Tool::MoveTicket).await
}

async fn talk_reply(fed: Shared, path: AgentPath, request: Request) -> Response {
    call(fed, path, request, Tool::TalkReply).await
}

async fn directory(fed: Shared, path: AgentPath, request: Request) -> Response {
    call(fed, path, request, Tool::Directory).await
}

async fn org_version(fed: Shared, path: AgentPath, request: Request) -> Response {
    call(fed, path, request, Tool::OrgVersion).await
}

async fn write_agent_message(fed: Shared, path: AgentPath, request: Request) -> Response {
    call(fed, path, request, Tool::WriteAgentMessage).await
}

async fn agent_messages(fed: Shared, path: AgentPath, request: Request) -> Response {
    call(fed, path, request, Tool::AgentMessages).await
}

async fn call(
    State(fed): Shared,
    Path((org, team, name)): AgentPath,
    request: Request,
    tool: Tool,
) -> Response {
    let method = request.method().clone();
    let uri = request
        .extensions()
        .get::<OriginalUri>()
        .map_or_else(|| request.uri().clone(), |original| original.0.clone());
    let result = async {
        let (org, team) = (parse_id(&org)?, parse_id(&team)?);
        let caller = caller_of(request.headers(), &request);
        let auth = auth_of(request.headers());
        let body = axum::body::to_bytes(request.into_body(), BODY_LIMIT)
            .await
            .map_err(|_| Error::bad_request(format!("a body is at most {BODY_LIMIT} bytes")))?;
        if method == Method::GET && !body.is_empty() {
            return Err(Error::bad_request("a GET has no body"));
        }
        let target = uri
            .path_and_query()
            .map_or(uri.path(), |target| target.as_str());
        let call = Call {
            method: method.as_str(),
            target,
            body: &body,
            org: &org,
            team: &team,
            name: &name,
            caller: caller.as_deref(),
        };
        let grant = admit(&fed.node, &auth, &call)?;
        let by = By::AgentKey(grant.public_key.fingerprint());
        run(&fed.node, &org, &team, &name, &by, tool, &body).await
    };
    respond(&fed, &method, &uri, result.await)
}

/// The tool's answer, as JSON.
async fn run(
    node: &Node,
    org: &Id,
    team: &Id,
    name: &str,
    by: &By,
    tool: Tool,
    body: &Bytes,
) -> Result<serde_json::Value, Error> {
    match tool {
        Tool::Ask => json(agent_tools::ask(node, org, team, name, by, body_of::<Ask>(body)?).await),
        Tool::Requests => json(agent_tools::inbox(node, org, team, name, by).await),
        Tool::Reply => {
            let reply: AgentReply = body_of(body)?;
            agent_tools::reply(node, org, team, name, by, reply).await?;
            json(Ok(Decided {}))
        }
        Tool::Close => {
            let close: AgentClose = body_of(body)?;
            agent_tools::close(node, org, team, name, by, close).await?;
            json(Ok(Decided {}))
        }
        Tool::MoveTicket => {
            let moved: AgentMoveTicket = body_of(body)?;
            agent_tools::move_ticket(node, org, team, name, by, moved).await?;
            json(Ok(Decided {}))
        }
        Tool::TalkReply => {
            let reply: AgentTalkReply = body_of(body)?;
            json(agent_tools::talk_reply(node, org, team, name, by, reply).await)
        }
        Tool::Directory => json(agent_tools::directory(node, org, team, name, by).await),
        Tool::OrgVersion => json(agent_tools::org_version(node, org, name)),
        Tool::WriteAgentMessage => {
            let to_send: ToSend = body_of(body)?;
            json(agent_tools::write_agent_message(node, org, team, name, by, to_send).await)
        }
        Tool::AgentMessages => {
            json(agent_tools::agent_message_log(node, org, team, name, by).await)
        }
        Tool::Timeline => {
            let batch: TimelineBatch = body_of(body)?;
            intake::send(node, org, team, name, by, batch).await?;
            json(Ok(Decided {}))
        }
    }
}

fn json<T: Serialize>(result: Result<T, Error>) -> Result<serde_json::Value, Error> {
    result.and_then(|value| {
        serde_json::to_value(value).map_err(|error| Error::internal(error.to_string()))
    })
}

fn body_of<T: DeserializeOwned>(body: &Bytes) -> Result<T, Error> {
    serde_json::from_slice(body).map_err(|_| Error::bad_request("malformed body"))
}

/// The four headers, each empty when missing or not text.
fn auth_of(headers: &HeaderMap) -> CallAuth {
    let header = |name: &str| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_owned()
    };
    CallAuth {
        key: header(KEY_HEADER),
        date: header(DATE_HEADER),
        audience: header(AUDIENCE_HEADER),
        signature: header(SIGNATURE_HEADER),
    }
}

/// Where the call came from, once the server gave the peer's address.
fn caller_of(headers: &HeaderMap, request: &Request) -> Option<String> {
    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(peer)| peer.ip())?;
    let named = headers
        .get("cf-connecting-ip")
        .and_then(|value| value.to_str().ok());
    Some(caller(peer, named).to_string())
}

/// A peer on this machine is the tunnel, and Cloudflare's `CF-Connecting-IP` (`named`) says who called through it; a
/// peer elsewhere is the caller, whatever it says of itself.
fn caller(peer: IpAddr, named: Option<&str>) -> IpAddr {
    match named.and_then(|ip| ip.parse::<IpAddr>().ok()) {
        Some(named) if peer.is_loopback() => named,
        _ => peer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_tunnel_on_this_machine_names_the_caller() {
        let tunnel: IpAddr = "127.0.0.1".parse().unwrap();
        let remote: IpAddr = "198.51.100.4".parse().unwrap();
        let named = "203.0.113.7".parse::<IpAddr>().unwrap();
        assert_eq!(caller(tunnel, Some("203.0.113.7")), named);
        assert_eq!(caller(tunnel, None), tunnel);
        assert_eq!(caller(tunnel, Some("not an address")), tunnel);
        assert_eq!(
            caller(remote, Some("203.0.113.7")),
            remote,
            "a peer elsewhere names itself"
        );
    }
}
