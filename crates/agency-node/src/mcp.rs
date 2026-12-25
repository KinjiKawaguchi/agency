//! `agency mcp` (agency#1167): an MCP server over stdio for one agent of a team this node runs, so that an agent uses
//! Agency the way its runtime loads any tool. It speaks JSON-RPC 2.0, one message a line, and answers `initialize`,
//! `ping`, `tools/list` and `tools/call`; each tool is one call to the node's agent routes over loopback, where the
//! node does the checks (docs/protocol.md, "Agents' tools"). A request in the modern era of MCP, which names its
//! version in `params._meta`, is answered by `modern`, which also offers the `request-page` skill.
//!
//! On the node's machine a loopback client is the node's owner, so the agent's name is what `--as` says: the routes
//! keep agents apart from each other's requests, and do not stand between a process of this machine and the owner.
//! With an agent key (`KeyedNode`), each call is signed and the node holds it to the one agent the key was granted to.
mod held_unit;
mod keyed_node;
mod modern;
mod node_calls;
pub mod org_changes;
mod org_messages;
mod page_check;
mod page_template;
mod request_page;
mod send;
mod skill;
mod timeline;
mod tools;
pub mod unit_figures;

pub use held_unit::{opening, HeldUnit, OpenNode};
pub use keyed_node::KeyedNode;
pub use node_calls::{
    may_have_been_taken, was_not_sent, Answer, LoopbackNode, NodeCalls, REVIEW_TIMEOUT,
};
pub use send::{checked_text, send_message, Outcome};
pub use timeline::send_timeline;

use crate::page_check::PageCheck;
use agency_proto::Id;
use org_changes::UnitHolder;
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt};

/// The MCP versions this server speaks, newest first. A client that asks for another is answered with the newest.
pub const PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

/// What the server tells an agent's runtime about itself, which runtimes show the agent.
const INSTRUCTIONS: &str = "Agency is how this team works with its people. When you need a decision, an approval, or something only a person knows, ask with ask_owner instead of asking in chat, then read the answer with my_requests. Use directory to find whom to ask about what. A request's body is a page by default: read the request-page skill (or page_guide) before you write one.";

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
    /// How `ask_owner` checks a request's page before it files the request.
    pages: PageCheck,
    /// The unit whose delegated key the server holds, which gives the agent `change_org` and `set_budgets_and_targets`.
    unit: Option<Arc<dyn UnitHolder>>,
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
            pages: PageCheck::of_this_program(),
            unit: None,
        }
    }

    /// The same server, holding the delegated key of a unit: the agent changes the org below it with `change_org`, and the
    /// budgets and targets of the units below it with `set_budgets_and_targets`.
    pub fn holding_unit(self, unit: Arc<dyn UnitHolder>) -> Self {
        Self {
            unit: Some(unit),
            ..self
        }
    }

    /// The same server, checking pages with `pages`.
    pub fn checking_pages_with(self, pages: PageCheck) -> Self {
        Self { pages, ..self }
    }

    /// The same server, with the tools that read the org's numbers: for the agent that reviews how the org is doing.
    pub fn reading_numbers(self) -> Self {
        Self {
            reads_numbers: true,
            ..self
        }
    }

    /// The server once the node answered a read of the agent's directory: a node that refuses it is said at the start,
    /// not at the agent's first tool call. Every refusal of a call with an agent key is the same 404, so one says what it
    /// can be.
    pub async fn started(self) -> Result<Self, String> {
        let path = format!("{}/directory", tools::agent_base(&self.agent));
        let answer = self.node.get(&path).await?;
        match answer.status {
            200 => Ok(self),
            404 => Err(format!(
                "the node refused the key for {}/{}/{}: the node does not offer agent keys (agentKeys), no grant there holds this key for that agent (agency agent-key list on that node), the key was revoked or has expired, this computer's clock is more than 5 minutes behind the node's or 30 seconds ahead of it, or the node started less than 30 seconds ago",
                self.agent.org, self.agent.team, self.agent.name
            )),
            status => Err(format!(
                "the node answered {status} to a read of the agent's directory: {}",
                answer.body["error"].as_str().unwrap_or("no reason given")
            )),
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
        match modern::era_of(&params) {
            modern::Era::Legacy => {}
            modern::Era::Modern { takes_skills } => {
                return Some(self.modern(id, method, &params, takes_skills).await)
            }
            modern::Era::Refused(code, message, data) => {
                return Some(modern::refused(id, code, &message, data))
            }
        }
        Some(match method {
            "initialize" => result(id, initialized(&params)),
            "ping" => result(id, json!({})),
            "tools/list" => result(id, json!({ "tools": self.tools() })),
            "tools/call" => result(id, self.call(&params).await),
            _ => error(id, METHOD_NOT_FOUND, "no such method"),
        })
    }

    fn tools(&self) -> Vec<Value> {
        let mut tools = tools::list(self.reads_numbers);
        if let Some(unit) = &self.unit {
            tools.push(org_changes::tool(&unit.unit()));
            tools.push(unit_figures::tool(&unit.unit()));
        }
        tools
    }

    async fn call(&self, params: &Value) -> Value {
        let name = params.get("name").and_then(Value::as_str);
        let given = || {
            params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}))
        };
        match (&self.unit, name) {
            (Some(unit), Some(org_changes::CHANGE_ORG)) => {
                org_changes::call(&self.agent, unit.as_ref(), given()).await
            }
            (Some(unit), Some(unit_figures::SET_BUDGETS_AND_TARGETS)) => {
                unit_figures::call(&self.agent, unit.as_ref(), given()).await
            }
            _ => {
                tools::call(
                    &self.agent,
                    &self.node,
                    params,
                    self.reads_numbers,
                    &self.pages,
                )
                .await
            }
        }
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
        "serverInfo": modern::server_info(),
        "instructions": INSTRUCTIONS,
    })
}

#[cfg(test)]
mod tests;
