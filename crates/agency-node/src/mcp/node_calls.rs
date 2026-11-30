//! How `agency mcp` reaches its node: HTTP over loopback, where the node takes the call as its owner's. A write carries
//! the node's write token (`x-agency-token`), read from `GET /api/session` as a client that does not read the page
//! reads it, and read again once when the node refuses it, as after the node restarted.
use serde_json::Value;
use std::future::Future;
use std::sync::Mutex;
use std::time::Duration;

const TOKEN_HEADER: &str = "x-agency-token";

/// The node's answer: its HTTP status and its JSON body (`null` when the body was not JSON).
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub status: u16,
    pub body: Value,
}

/// The calls a tool makes; `Err` when the node did not answer at all.
pub trait NodeCalls: Send + Sync {
    fn get(&self, path: &str) -> impl Future<Output = Result<Answer, String>> + Send;
    fn post(&self, path: &str, body: Value) -> impl Future<Output = Result<Answer, String>> + Send;
}

/// Longer than the 20 seconds a node gives a team's runtime, so that the node's own answer comes back.
const TIMEOUT: Duration = Duration::from_secs(45);

/// The node at `base` (`http://127.0.0.1:<port>`).
pub struct LoopbackNode {
    base: String,
    client: reqwest::Client,
    token: Mutex<Option<String>>,
}

impl LoopbackNode {
    pub fn new(base: impl Into<String>) -> Result<Self, String> {
        // Loopback carries the write token: never through a proxy of the environment.
        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(TIMEOUT)
            .build()
            .map_err(|error| error.to_string())?;
        Ok(Self {
            base: base.into(),
            client,
            token: Mutex::new(None),
        })
    }

    /// The write token, read from the node when this server has none yet or `is_stale`.
    async fn token(&self, is_stale: bool) -> Result<String, String> {
        let kept = self
            .token
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        if let (Some(token), false) = (kept, is_stale) {
            return Ok(token);
        }
        let session = Self::answer(self.client.get(format!("{}/api/session", self.base))).await?;
        let token = session.body["writeToken"]
            .as_str()
            .ok_or("the node gave no write token")?
            .to_owned();
        *self
            .token
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(token.clone());
        Ok(token)
    }

    async fn post_with(&self, path: &str, body: &Value, is_stale: bool) -> Result<Answer, String> {
        let token = self.token(is_stale).await?;
        let sent = self
            .client
            .post(format!("{}{path}", self.base))
            .header(TOKEN_HEADER, token)
            .json(body);
        Self::answer(sent).await
    }

    async fn answer(sent: reqwest::RequestBuilder) -> Result<Answer, String> {
        let response = sent
            .send()
            .await
            .map_err(|error| format!("the node did not answer: {error}"))?;
        let status = response.status().as_u16();
        let text = response
            .text()
            .await
            .map_err(|error| format!("the node's answer was cut: {error}"))?;
        let body = serde_json::from_str(&text).unwrap_or(Value::Null);
        Ok(Answer { status, body })
    }
}

impl NodeCalls for LoopbackNode {
    async fn get(&self, path: &str) -> Result<Answer, String> {
        Self::answer(self.client.get(format!("{}{path}", self.base))).await
    }

    async fn post(&self, path: &str, body: Value) -> Result<Answer, String> {
        let answer = self.post_with(path, &body, false).await?;
        let is_token_refused = answer.status == 403
            && answer.body["error"]
                .as_str()
                .is_some_and(|reason| reason.contains("write token"));
        if is_token_refused {
            return self.post_with(path, &body, true).await;
        }
        Ok(answer)
    }
}

/// `segment` as one segment of a path: every byte but the unreserved ones percent-encoded.
pub(crate) fn path_segment(segment: &str) -> String {
    segment
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}
