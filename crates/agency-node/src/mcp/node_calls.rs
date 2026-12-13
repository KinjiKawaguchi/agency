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

/// How long a review of the org (`agency progress`, `agency plan-suggest`) is waited for: the node reads the teams of the
/// org on other nodes and GitHub, each for the time it is allowed, and answers what it has by then.
pub const REVIEW_TIMEOUT: Duration = Duration::from_secs(90);

/// The node at `base` (`http://127.0.0.1:<port>`).
pub struct LoopbackNode {
    base: String,
    client: reqwest::Client,
    token: Mutex<Option<String>>,
    timeout: Duration,
}

/// How the words of a call that got no answer begin when no connection was made.
const CANNOT_REACH: &str = "cannot reach the node at ";

/// Whether what a failed call says is that the request never left this machine (no connection was made): the node has not seen it, and the call may be made again.
pub fn was_not_sent(why: &str) -> bool {
    why.starts_with(CANNOT_REACH)
}

/// Whether what a failed call says is that the request may have reached the node: it took the call and did not answer in time, the answer was cut, or the
/// connection failed on the way. The node may hold what was sent, so a call that is not safe to make twice is not made again at once.
pub fn may_have_been_taken(why: &str) -> bool {
    (why.starts_with("the node at ") && why.contains(" took the call but did not answer"))
        || why.starts_with("the node did not answer")
        || why.starts_with("the node's answer was cut")
}

/// What a call to the node at `base` that failed says. A node that was not reached is not running (or not there); one
/// that was reached and answered late is running and busy, which a reader must not mistake for the first.
fn failure(base: &str, timeout: Duration, error: &reqwest::Error) -> String {
    if error.is_timeout() {
        format!(
            "the node at {base} took the call but did not answer within {} seconds; it is running, and probably still reading GitHub or its teams' nodes: try again in a minute",
            timeout.as_secs()
        )
    } else if error.is_connect() {
        format!("{CANNOT_REACH}{base}: is it running? ({error})")
    } else {
        format!("the node did not answer: {error}")
    }
}

/// The node's answer to `sent`, a call to the node at `base` waited for at most `timeout`.
pub(super) async fn answer_of(
    sent: reqwest::RequestBuilder,
    base: &str,
    timeout: Duration,
) -> Result<Answer, String> {
    let response = sent
        .send()
        .await
        .map_err(|error| failure(base, timeout, &error))?;
    let status = response.status().as_u16();
    let text = response.text().await.map_err(|error| {
        if error.is_timeout() {
            failure(base, timeout, &error)
        } else {
            format!("the node's answer was cut: {error}")
        }
    })?;
    let body = serde_json::from_str(&text).unwrap_or(Value::Null);
    Ok(Answer { status, body })
}

impl LoopbackNode {
    pub fn new(base: impl Into<String>) -> Result<Self, String> {
        Self::waiting(base, TIMEOUT)
    }

    /// The node at `base`, a call waited for at most `timeout`.
    pub fn waiting(base: impl Into<String>, timeout: Duration) -> Result<Self, String> {
        // Loopback carries the write token: never through a proxy of the environment.
        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(timeout)
            .build()
            .map_err(|error| error.to_string())?;
        Ok(Self {
            base: base.into(),
            client,
            token: Mutex::new(None),
            timeout,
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
        let session = self
            .answer(self.client.get(format!("{}/api/session", self.base)))
            .await?;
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
        self.answer(sent).await
    }

    async fn answer(&self, sent: reqwest::RequestBuilder) -> Result<Answer, String> {
        answer_of(sent, &self.base, self.timeout).await
    }
}

impl NodeCalls for LoopbackNode {
    async fn get(&self, path: &str) -> Result<Answer, String> {
        self.answer(self.client.get(format!("{}{path}", self.base)))
            .await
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

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// A node that takes the call and answers only after `delay`, as a node does that is reading GitHub.
    async fn slow_node(delay: Duration) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    return;
                };
                tokio::spawn(async move {
                    let mut buffer = [0u8; 1024];
                    let _ = socket.read(&mut buffer).await;
                    tokio::time::sleep(delay).await;
                    let _ = socket
                        .write_all(b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}")
                        .await;
                });
            }
        });
        base
    }

    #[tokio::test]
    async fn a_failed_call_says_whether_the_node_may_have_taken_it() {
        // No connection: the request never left, and may be made again.
        let closed = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", closed.local_addr().unwrap());
        drop(closed);
        let node = LoopbackNode::waiting(base, Duration::from_millis(500)).unwrap();
        let said = node.get("/api/orgs/acme/progress").await.unwrap_err();
        assert!(was_not_sent(&said) && !may_have_been_taken(&said), "{said}");

        // The node took the call and was too slow to answer.
        let base = slow_node(Duration::from_millis(600)).await;
        let node = LoopbackNode::waiting(base, Duration::from_millis(150)).unwrap();
        let said = node.get("/api/orgs/acme/progress").await.unwrap_err();
        assert!(may_have_been_taken(&said) && !was_not_sent(&said), "{said}");

        // The node answered and the answer was cut.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut buffer = [0u8; 1024];
                let _ = socket.read(&mut buffer).await;
                let _ = socket
                    .write_all(b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 100\r\nconnection: close\r\n\r\n{}")
                    .await;
            }
        });
        let node = LoopbackNode::waiting(base, Duration::from_millis(500)).unwrap();
        let said = node.get("/api/orgs/acme/progress").await.unwrap_err();
        assert!(may_have_been_taken(&said) && !was_not_sent(&said), "{said}");
    }

    #[tokio::test]
    async fn a_late_answer_is_a_node_that_is_running_and_busy_never_one_that_is_not_running() {
        let base = slow_node(Duration::from_millis(600)).await;
        let node = LoopbackNode::waiting(base, Duration::from_millis(150)).unwrap();
        let said = node.get("/api/orgs/acme/progress").await.unwrap_err();
        assert!(said.contains("did not answer within"), "{said}");
        assert!(
            said.contains("it is running") && said.contains("try again in a minute"),
            "{said}"
        );
        assert!(
            !said.contains("not running") && !said.contains("cannot reach"),
            "{said}"
        );
    }

    #[tokio::test]
    async fn a_node_that_answers_within_the_time_is_answered() {
        let base = slow_node(Duration::from_millis(50)).await;
        let node = LoopbackNode::waiting(base, Duration::from_secs(5)).unwrap();
        let answer = node.get("/api/about").await.unwrap();
        assert_eq!(answer.status, 200);
    }

    #[tokio::test]
    async fn a_node_that_is_not_there_is_said_to_be_unreachable_and_not_to_be_slow() {
        // A port that nothing listens on: bind, note it, let go.
        let port = {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            listener.local_addr().unwrap().port()
        };
        let node =
            LoopbackNode::waiting(format!("http://127.0.0.1:{port}"), Duration::from_secs(5))
                .unwrap();
        let said = node.get("/api/about").await.unwrap_err();
        assert!(
            said.contains("cannot reach the node") && said.contains("is it running?"),
            "{said}"
        );
        assert!(!said.contains("did not answer within"), "{said}");
    }
}
