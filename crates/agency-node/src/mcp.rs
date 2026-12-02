//! `agency mcp` (agency#1167): an MCP server over stdio for one agent of a team this node runs, so that an agent uses
//! Agency the way its runtime loads any tool. It speaks JSON-RPC 2.0, one message a line, and answers `initialize`,
//! `ping`, `tools/list` and `tools/call`; each tool is one call to the node's agent routes over loopback, where the
//! node does the checks (docs/protocol.md, "Agents' tools").
//!
//! On the node's machine a loopback client is the node's owner, so the agent's name is what `--as` says: the routes
//! keep agents apart from each other's requests, and do not stand between a process of this machine and the owner.
mod node_calls;
mod org_messages;
mod tools;

pub use node_calls::{Answer, LoopbackNode, NodeCalls, REVIEW_TIMEOUT};

use agency_proto::Id;
use serde_json::{json, Value};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt};

/// The MCP versions this server speaks, newest first. A client that asks for another is answered with the newest.
pub const PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

/// What the server tells an agent's runtime about itself, which runtimes show the agent.
const INSTRUCTIONS: &str = "Agency is how this team works with its people. When you need a decision, an approval, or something only a person knows, ask with ask_owner instead of asking in chat, then read the answer with my_requests. Use directory to find whom to ask about what.";

/// The agent the server acts for: a participant of a team this node runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agent {
    pub org: Id,
    pub team: Id,
    pub name: String,
}

/// An MCP server for one agent, calling the node through `node`.
pub struct Server<N> {
    agent: Agent,
    node: N,
    /// Whether the agent also has the tools that read the org's numbers (`funding_forecast`).
    reads_numbers: bool,
}

/// A JSON-RPC error code: the method is not one this server has.
const METHOD_NOT_FOUND: i64 = -32601;
/// A JSON-RPC error code: the message is not valid JSON.
const PARSE_ERROR: i64 = -32700;
/// A JSON-RPC error code: the message is not a request this server reads.
const INVALID_REQUEST: i64 = -32600;

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn result(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

impl<N: NodeCalls> Server<N> {
    pub fn new(agent: Agent, node: N) -> Self {
        Self {
            agent,
            node,
            reads_numbers: false,
        }
    }

    /// The same server, with the tools that read the org's numbers: for the agent that reviews how the org is doing.
    pub fn reading_numbers(self) -> Self {
        Self {
            reads_numbers: true,
            ..self
        }
    }

    /// The answer to one message, or `None` for a notification (a message with no `id`), which is never answered.
    pub async fn handle(&self, message: Value) -> Option<Value> {
        let Some(object) = message.as_object() else {
            return Some(error(
                Value::Null,
                INVALID_REQUEST,
                "not a JSON-RPC message",
            ));
        };
        let id = object.get("id").cloned()?;
        let method = object.get("method").and_then(Value::as_str).unwrap_or("");
        let params = object.get("params").cloned().unwrap_or(Value::Null);
        Some(match method {
            "initialize" => result(id, initialized(&params)),
            "ping" => result(id, json!({})),
            "tools/list" => result(id, json!({ "tools": tools::list(self.reads_numbers) })),
            "tools/call" => result(
                id,
                tools::call(&self.agent, &self.node, &params, self.reads_numbers).await,
            ),
            _ => error(id, METHOD_NOT_FOUND, "no such method"),
        })
    }

    /// Reads messages from `input` until it closes, one a line, and writes each answer to `output` as one line.
    pub async fn serve<R, W>(&self, input: R, mut output: W) -> std::io::Result<()>
    where
        R: AsyncBufRead + Unpin,
        W: AsyncWrite + Unpin,
    {
        let mut lines = input.lines();
        while let Some(line) = lines.next_line().await? {
            if line.trim().is_empty() {
                continue;
            }
            let answer = match serde_json::from_str::<Value>(&line) {
                Ok(message) => self.handle(message).await,
                Err(_) => Some(error(Value::Null, PARSE_ERROR, "not JSON")),
            };
            if let Some(answer) = answer {
                output.write_all(answer.to_string().as_bytes()).await?;
                output.write_all(b"\n").await?;
                output.flush().await?;
            }
        }
        Ok(())
    }
}

/// The answer to `initialize`: the version the client asked for when this server speaks it, else the newest.
fn initialized(params: &Value) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str);
    let version = asked
        .filter(|asked| PROTOCOL_VERSIONS.contains(asked))
        .unwrap_or(PROTOCOL_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": {} },
        "serverInfo": { "name": "agency", "version": env!("CARGO_PKG_VERSION") },
        "instructions": INSTRUCTIONS,
    })
}

#[cfg(test)]
mod tests;
