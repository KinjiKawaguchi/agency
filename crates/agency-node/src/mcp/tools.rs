//! The tools of `agency mcp`, each said in words an agent reads to know when to use it, and each one call to the
//! node's agent routes. What the node refuses comes back as a tool error with the node's status and reason.
use super::node_calls::{path_segment, Answer, NodeCalls};
use super::Agent;
use agency_proto::agent_tools::{AgentClose, AgentReply, AgentTalkReply, Ask};
use serde_json::{json, Map, Value};

const ASK_OWNER: &str = "ask_owner";
const MY_REQUESTS: &str = "my_requests";
const REPLY: &str = "reply";
const DIRECTORY: &str = "directory";
const TALK_REPLY: &str = "talk_reply";
const CLOSE_REQUEST: &str = "close_request";

fn option_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "key": { "type": "string", "description": "A short key, up to 20 characters, such as a or keep" },
            "text": { "type": "string", "description": "The option in one line, up to 300 characters" },
            "isRecommended": { "type": "boolean", "description": "Whether you recommend it" },
            "detail": { "type": "string", "description": "What choosing it changes: cost, people, scope" }
        },
        "required": ["key", "text"]
    })
}

fn ask_owner() -> Value {
    json!({
        "name": ASK_OWNER,
        "description": "Ask a person of your team a question, or propose choices, and get the answer later with my_requests. Use it whenever you need a decision, an approval, or something only a person knows, instead of asking in chat or waiting: the request reaches the team owner's inbox on the web and on the phone and stays there until it is answered. By default it goes to the team's owner; to ask someone else, find their name with directory and pass it as to. A question needs only a title and the background in context. A proposal offers 2 to 8 options, one of which may be recommended. Put a longer proposal in document, as Markdown. Returns the request's id.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "title": { "type": "string", "description": "What you ask, in one line, up to 200 characters" },
                "context": { "type": "string", "description": "What the person needs to know to answer, up to 4000 characters" },
                "kind": { "type": "string", "enum": ["question", "proposal"], "description": "question (the default) or proposal" },
                "options": { "type": "array", "items": option_schema(), "description": "For a proposal: 2 to 8 options" },
                "document": { "type": "string", "description": "A longer proposal, as Markdown, up to 40000 characters" },
                "to": { "type": "string", "description": "Whom to ask, by their name in your team (see directory); the team's owner when left out" },
                "issue": { "type": "string", "description": "The work item it is about, as <repo>#<number>" },
                "blocks": { "type": "array", "items": { "type": "string" }, "description": "Who or what waits for the answer: up to 20 names or work items" }
            },
            "required": ["title"]
        }
    })
}

fn my_requests() -> Value {
    json!({
        "name": MY_REQUESTS,
        "description": "Read your own requests, with their threads, and the messages members wrote to you. Use it to see whether the requests you filed with ask_owner were answered: an answer, and any question a person asked back, is in the request's thread. A request no longer listed is closed. The messages are those written to you in a conversation, each with its id and whether you answered it.",
        "inputSchema": { "type": "object", "properties": {} }
    })
}

fn reply() -> Value {
    json!({
        "name": REPLY,
        "description": "Write in the thread of one of your own requests, for example to answer a question the person asked back. The turn goes back to the person the request is addressed to. You can reply only to requests you filed.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "request": { "type": "string", "description": "The request's id, as my_requests gives it" },
                "text": { "type": "string", "description": "Your reply, up to 4000 characters" }
            },
            "required": ["request", "text"]
        }
    })
}

fn directory() -> Value {
    json!({
        "name": DIRECTORY,
        "description": "Who in the org to ask about what: its members, its positions and the outside parties it works with, what to ask each about, and the names they have in the teams of this node. Read it before ask_owner when your question is for someone other than your team's owner, and pass their name in your team as to.",
        "inputSchema": { "type": "object", "properties": {} }
    })
}

fn close_request() -> Value {
    json!({
        "name": CLOSE_REQUEST,
        "description": "Close one of your own requests once you have acted on its answer, with a short note of what you did. Do it as soon as the answer has been used, so that the request leaves my_requests and the team is not reminded of it again. Only an answered request closes: one that still waits for the person's answer is refused.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "request": { "type": "string", "description": "The request's id, as my_requests gives it" },
                "note": { "type": "string", "description": "What you did with the answer, in a line or a few, up to 4000 characters" }
            },
            "required": ["request"]
        }
    })
}

fn talk_reply() -> Value {
    json!({
        "name": TALK_REPLY,
        "description": "Answer a message a member wrote to you in a conversation, by the message's id (see the messages in my_requests). Each message takes one answer. An answer that looks as if it holds a secret is held back and not shown, and the result says so.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "message": { "type": "string", "description": "The message's id, as my_requests gives it" },
                "text": { "type": "string", "description": "Your answer, up to 4000 characters" }
            },
            "required": ["message", "text"]
        }
    })
}

/// The tools, as `tools/list` gives them.
pub fn list() -> Vec<Value> {
    vec![
        ask_owner(),
        my_requests(),
        reply(),
        directory(),
        close_request(),
        talk_reply(),
    ]
}

/// A tool's result: its text, and whether it is an error.
fn said(text: String, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
}

fn shown(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

/// The node's answer as the agent reads it: the body when it is a success, the status and the reason when not.
fn answered(answer: Result<Answer, String>, done: impl FnOnce(&Value) -> String) -> Value {
    match answer {
        Ok(answer) if (200..300).contains(&answer.status) => said(done(&answer.body), false),
        Ok(answer) => {
            let reason = answer
                .body
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("no reason given");
            said(format!("Refused ({}): {reason}", answer.status), true)
        }
        Err(reason) => said(reason, true),
    }
}

/// The arguments as `T`, or a tool error that says what is wrong with them.
fn arguments<T: serde::de::DeserializeOwned>(arguments: Value, what: &str) -> Result<T, Value> {
    serde_json::from_value(arguments)
        .map_err(|error| said(format!("The arguments are not {what}: {error}"), true))
}

/// The answer to `tools/call`.
pub async fn call<N: NodeCalls>(agent: &Agent, node: &N, params: &Value) -> Value {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let given = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let base = format!(
        "/api/orgs/{}/teams/{}/agents/{}",
        agent.org,
        agent.team,
        path_segment(&agent.name)
    );
    let result = match name {
        ASK_OWNER => ask(node, &base, given).await,
        MY_REQUESTS => Ok(answered(node.get(&format!("{base}/requests")).await, shown)),
        REPLY => reply_in_thread(node, &base, given).await,
        DIRECTORY => Ok(answered(
            node.get(&format!("{base}/directory")).await,
            shown,
        )),
        TALK_REPLY => answer_message(node, &base, given).await,
        CLOSE_REQUEST => close(node, &base, given).await,
        _ => Err(said(format!("There is no tool {name}."), true)),
    };
    result.unwrap_or_else(|refused| refused)
}

async fn ask<N: NodeCalls>(node: &N, base: &str, given: Value) -> Result<Value, Value> {
    let mut given: Map<String, Value> = arguments(given, "a request")?;
    given
        .entry("kind")
        .or_insert_with(|| Value::from("question"));
    let ask: Ask = arguments(Value::Object(given), "a request")?;
    let body = serde_json::to_value(&ask).unwrap_or_default();
    let answer = node.post(&format!("{base}/ask"), body).await;
    Ok(answered(answer, |body| {
        let id = body.get("id").and_then(Value::as_str).unwrap_or("?");
        format!("Filed request {id}. Its answer will be in its thread in my_requests.")
    }))
}

async fn close<N: NodeCalls>(node: &N, base: &str, given: Value) -> Result<Value, Value> {
    let close: AgentClose = arguments(given, "a closing")?;
    let body = serde_json::to_value(&close).unwrap_or_default();
    let answer = node.post(&format!("{base}/close"), body).await;
    Ok(answered(answer, |_| {
        format!("Closed request {}.", close.request)
    }))
}

async fn reply_in_thread<N: NodeCalls>(node: &N, base: &str, given: Value) -> Result<Value, Value> {
    let reply: AgentReply = arguments(given, "a reply")?;
    let body = serde_json::to_value(&reply).unwrap_or_default();
    let answer = node.post(&format!("{base}/reply"), body).await;
    Ok(answered(answer, |_| {
        format!("Replied in the thread of request {}.", reply.request)
    }))
}

async fn answer_message<N: NodeCalls>(node: &N, base: &str, given: Value) -> Result<Value, Value> {
    let mut given: Map<String, Value> = arguments(given, "an answer")?;
    if let Some(message) = given.remove("message") {
        given.insert("inReplyTo".into(), message);
    }
    let answer: AgentTalkReply = arguments(Value::Object(given), "an answer")?;
    let body = serde_json::to_value(&answer).unwrap_or_default();
    let sent = node.post(&format!("{base}/talk-reply"), body).await;
    Ok(answered(sent, |body| {
        if body.get("held").and_then(Value::as_bool) == Some(true) {
            "Your answer looked as if it held a secret, so it was held back and not shown."
                .to_owned()
        } else {
            "Answered.".to_owned()
        }
    }))
}
