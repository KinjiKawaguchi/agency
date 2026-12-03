//! How `agency mcp --key` reaches its node: each call signed with the agent's key, to the keyed routes under
//! `/fed/v1/teams/<org>/<team>/agents/<name>/` (docs/protocol.md, "Agent keys"). The key acts for its one agent only,
//! so a call to any other route is refused here, before anything is sent.
use super::node_calls::{answer_of, Answer, NodeCalls};
use agency_proto::agent_call::{
    AgentCall, AUDIENCE_HEADER, DATE_HEADER, KEY_HEADER, SIGNATURE_HEADER,
};
use agency_proto::clock::{self, OffsetDateTime};
use agency_proto::AccountKey;
use reqwest::{Method, Url};
use serde_json::Value;
use std::time::Duration;

/// Longer than the 20 seconds a node gives a team's runtime, so that the node's own answer comes back.
const TIMEOUT: Duration = Duration::from_secs(45);

/// The node at `base`, whose id is `audience`, called with `key`.
pub struct KeyedNode {
    base: String,
    audience: String,
    key: AccountKey,
    client: reqwest::Client,
}

impl KeyedNode {
    /// `audience` is the node's id (`agency_proto::client::node_id` of the `url` it is configured with), which every
    /// call names so that it is good at that node only.
    pub fn new(
        base: impl Into<String>,
        audience: impl Into<String>,
        key: AccountKey,
    ) -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|error| error.to_string())?;
        Ok(Self {
            base: base.into(),
            audience: audience.into(),
            key,
            client,
        })
    }

    async fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Answer, String> {
        let keyed = keyed_path(path).ok_or_else(|| {
            "this tool is not offered with an agent key: a key acts for its agent's own tools only".to_owned()
        })?;
        let url = Url::parse(&format!("{}{keyed}", self.base))
            .map_err(|error| format!("cannot make a URL of {keyed}: {error}"))?;
        // The target exactly as it goes on the wire, which the node checks the signature against.
        let target = match url.query() {
            Some(query) => format!("{}?{query}", url.path()),
            None => url.path().to_owned(),
        };
        let bytes = match &body {
            Some(body) => serde_json::to_vec(body).map_err(|error| error.to_string())?,
            None => vec![],
        };
        let date = clock::format_millis(OffsetDateTime::now_utc());
        let signature =
            AgentCall::new(method.as_str(), &target, &bytes, &date, &self.audience).sign(&self.key);
        let sent = self
            .client
            .request(method, url)
            .header(KEY_HEADER, String::from(self.key.public()))
            .header(DATE_HEADER, date)
            .header(AUDIENCE_HEADER, &self.audience)
            .header(SIGNATURE_HEADER, signature);
        let sent = match body {
            Some(_) => sent.header("content-type", "application/json").body(bytes),
            None => sent,
        };
        answer_of(sent, &self.base, TIMEOUT).await
    }
}

impl NodeCalls for KeyedNode {
    async fn get(&self, path: &str) -> Result<Answer, String> {
        self.call(Method::GET, path, None).await
    }

    async fn post(&self, path: &str, body: Value) -> Result<Answer, String> {
        self.call(Method::POST, path, Some(body)).await
    }
}

/// The keyed route of an agent's own tool (`/api/orgs/<org>/teams/<team>/agents/<name>/<tool>`, as the loopback route
/// is), with its query; `None` for any other route.
pub(crate) fn keyed_path(path: &str) -> Option<String> {
    let rest = path.strip_prefix("/api/orgs/")?;
    let mut parts = rest.splitn(6, '/');
    let (org, teams, team, agents, name, tool) = (
        parts.next()?,
        parts.next()?,
        parts.next()?,
        parts.next()?,
        parts.next()?,
        parts.next()?,
    );
    let is_named = [org, team, name, tool].iter().all(|part| !part.is_empty());
    (teams == "teams" && agents == "agents" && is_named)
        .then(|| format!("/fed/v1/teams/{org}/{team}/agents/{name}/{tool}"))
}

#[cfg(test)]
mod tests {
    use super::{keyed_path, KeyedNode, NodeCalls};
    use crate::mcp::{Agent, Server};
    use agency_proto::AccountKey;
    use agency_proto::Id;
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// A server that answers every request with `answer` and counts the requests it took.
    async fn answering(answer: String) -> (String, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let taken = Arc::new(AtomicUsize::new(0));
        let count = taken.clone();
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                count.fetch_add(1, Ordering::SeqCst);
                let answer = answer.clone();
                tokio::spawn(async move {
                    let mut buffer = [0u8; 4096];
                    let _ = socket.read(&mut buffer).await;
                    let _ = socket.write_all(answer.as_bytes()).await;
                });
            }
        });
        (base, taken)
    }

    #[tokio::test]
    async fn a_signed_call_never_follows_a_redirect() {
        let (elsewhere, taken_elsewhere) =
            answering("HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}".into())
                .await;
        let redirect = format!(
            "HTTP/1.1 307 Temporary Redirect\r\nlocation: {elsewhere}/fed/v1/teams/acme/app/agents/dev/ask\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
        );
        let (base, _) = answering(redirect).await;
        let node = KeyedNode::new(
            base,
            "02ae509c6b20999646d3c600687ee1bf",
            AccountKey::from_seed([1; 32]),
        )
        .unwrap();
        let answer = node
            .post(
                "/api/orgs/acme/teams/app/agents/dev/ask",
                json!({ "title": "Secret plan" }),
            )
            .await
            .unwrap();
        assert_eq!(answer.status, 307);
        assert_eq!(
            taken_elsewhere.load(Ordering::SeqCst),
            0,
            "the call went nowhere else"
        );
    }

    /// A server that answers `{}` to every request and keeps what each sent before its body: its request line and headers.
    async fn recording() -> (String, Arc<std::sync::Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let sent = Arc::new(std::sync::Mutex::new(Vec::new()));
        let kept = sent.clone();
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let kept = kept.clone();
                tokio::spawn(async move {
                    let mut buffer = vec![0u8; 16384];
                    let read = socket.read(&mut buffer).await.unwrap_or(0);
                    let text = String::from_utf8_lossy(&buffer[..read]);
                    let opening = text.split("\r\n\r\n").next().unwrap_or_default().to_owned();
                    kept.lock().unwrap().push(opening);
                    let answer = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}";
                    let _ = socket.write_all(answer.as_bytes()).await;
                });
            }
        });
        (base, sent)
    }

    /// Every tool an agent has with a key goes to its own keyed routes, signed, and nothing goes to `/api`: not
    /// `/api/session`, where the loopback client reads the owner's write token, and no request carries that token.
    #[tokio::test]
    async fn with_a_key_every_tool_reaches_the_agents_own_fed_routes_and_never_the_owners_api() {
        let (base, sent) = recording().await;
        let node = KeyedNode::new(
            base,
            "02ae509c6b20999646d3c600687ee1bf",
            AccountKey::from_seed([1; 32]),
        )
        .unwrap();
        let agent = Agent {
            org: Id::parse("acme").unwrap(),
            team: Id::parse("app").unwrap(),
            name: "dev".into(),
        };
        let server = Server::new(agent, node).started().await.unwrap();
        let message = "c".repeat(32);
        let calls = [
            ("ask_owner", json!({ "title": "May I deploy?" })),
            ("my_requests", json!({})),
            ("reply", json!({ "request": "r-1", "text": "Done." })),
            ("directory", json!({})),
            (
                "close_request",
                json!({ "request": "r-1", "note": "Merged." }),
            ),
            (
                "talk_reply",
                json!({ "message": message, "text": "Here it is." }),
            ),
            (
                "message_agent",
                json!({ "team": "web", "to": "reviewer", "text": "Ready." }),
            ),
            ("my_messages", json!({})),
        ];
        for (tool, arguments) in &calls {
            let asked = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": { "name": tool, "arguments": arguments } });
            let answer = server.handle(asked).await.unwrap();
            assert_eq!(answer["result"]["isError"], false, "{tool}: {answer}");
        }
        let sent = sent.lock().unwrap().clone();
        assert_eq!(
            sent.len(),
            calls.len() + 1,
            "the start's read and one call a tool: {sent:#?}"
        );
        for opening in &sent {
            let line = opening.lines().next().unwrap_or_default();
            let target = line.split(' ').nth(1).unwrap_or_default();
            assert!(
                target.starts_with("/fed/v1/teams/acme/app/agents/dev/"),
                "{line}"
            );
            let lowered = opening.to_ascii_lowercase();
            assert!(
                lowered.contains("\nx-agency-signature:"),
                "signed: {opening}"
            );
            for owners in ["x-agency-token", "cookie", "authorization"] {
                assert!(
                    !lowered.contains(&format!("\n{owners}:")),
                    "{owners} in {opening}"
                );
            }
        }
    }

    #[test]
    fn only_an_agents_own_tools_have_a_keyed_route() {
        assert_eq!(
            keyed_path("/api/orgs/acme/teams/app/agents/dev/agent-messages?limit=5").as_deref(),
            Some("/fed/v1/teams/acme/app/agents/dev/agent-messages?limit=5")
        );
        assert_eq!(
            keyed_path("/api/orgs/acme/teams/app/agents/dev/ask").as_deref(),
            Some("/fed/v1/teams/acme/app/agents/dev/ask")
        );
        for other in [
            "/api/funding/forecast?tool=claude",
            "/api/orgs/acme/progress",
            "/api/orgs/acme/agent-messages",
            "/api/orgs/acme/teams/app/view",
            "/api/session",
            "/api/me",
            "/api/orgs/acme/teams/app/agents/dev",
            "/api/orgs/acme/teams/app/agents//ask",
            "/api/orgs/acme/units/app/agents/dev/ask",
        ] {
            assert_eq!(keyed_path(other), None, "{other}");
        }
    }
}
