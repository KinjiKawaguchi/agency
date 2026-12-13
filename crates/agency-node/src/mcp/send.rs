//! One agent message written as `agent` through `node`, by the tool `message_agent` itself (`agency agent-key
//! send-message`, agency#4360): the call is the tool's, so a command and a model's tool call cannot differ. The node that
//! was not reached is told apart from the node that refused.
use super::{may_have_been_taken, was_not_sent, Agent, Answer, NodeCalls, Server};
use agency_core::secrets::looks_secret;
use agency_proto::message::{is_conversation_text, MAX_TEXT};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

/// How a send ended: the tool's sentence when the node took or queued the message, the node's reason when it refused it
/// or the tool could not run, why the node was not reached (the request never left: the caller may try again later), or
/// that the node took the call and gave no answer (the message may be there: look at `my_messages` before sending it again).
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Said(String),
    Refused(String),
    Unreached(String),
    Unsure(String),
}

/// Remembers the first call that got no answer from the node at all.
struct Watching<N> {
    inner: N,
    unreached: Arc<Mutex<Option<String>>>,
}

impl<N> Watching<N> {
    fn note(&self, answer: &Result<Answer, String>) {
        if let Err(why) = answer {
            self.unreached
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .get_or_insert_with(|| why.clone());
        }
    }
}

impl<N: NodeCalls> NodeCalls for Watching<N> {
    async fn get(&self, path: &str) -> Result<Answer, String> {
        let answer = self.inner.get(path).await;
        self.note(&answer);
        answer
    }

    async fn post(&self, path: &str, body: Value) -> Result<Answer, String> {
        let answer = self.inner.post(path, body).await;
        self.note(&answer);
        answer
    }
}

/// The text as it will be sent (a trailing line feed of a file dropped), or why it cannot be: 1 to 4000 characters, and not one that looks as if it holds a
/// secret. The reason never repeats the text.
pub fn checked_text(raw: &str) -> Result<String, String> {
    let text = raw.trim_end_matches('\n').to_owned();
    if !is_conversation_text(&text, MAX_TEXT) {
        return Err(format!(
            "an agent message is 1 to {MAX_TEXT} characters, with no control character but a line feed or a tab"
        ));
    }
    if looks_secret(&text) {
        return Err("the text looks as if it holds a secret, so it was not sent: write it again without the secret".to_owned());
    }
    Ok(text)
}

/// Writes `text` (as `checked_text` returned it) to `to` of team `to_team`.
pub async fn send_message<N: NodeCalls>(
    agent: Agent,
    node: N,
    to_team: &str,
    to: &str,
    in_reply_to: Option<&str>,
    text: &str,
) -> Outcome {
    let unreached = Arc::new(Mutex::new(None));
    let server = Server::new(
        agent,
        Watching {
            inner: node,
            unreached: unreached.clone(),
        },
    );
    let mut arguments = json!({ "team": to_team, "to": to, "text": text });
    if let Some(id) = in_reply_to {
        arguments["inReplyTo"] = json!(id);
    }
    let asked = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "message_agent", "arguments": arguments } });
    let answer = server.handle(asked).await;
    if let Some(why) = unreached
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
    {
        return if was_not_sent(&why) {
            Outcome::Unreached(why)
        } else if may_have_been_taken(&why) {
            Outcome::Unsure(why)
        } else {
            Outcome::Refused(why)
        };
    }
    let said = answer
        .as_ref()
        .and_then(|answer| answer["result"]["content"][0]["text"].as_str())
        .unwrap_or("the tool gave no answer")
        .to_owned();
    match answer.as_ref().map(|answer| &answer["result"]["isError"]) {
        Some(Value::Bool(false)) => Outcome::Said(said),
        _ => Outcome::Refused(said),
    }
}
