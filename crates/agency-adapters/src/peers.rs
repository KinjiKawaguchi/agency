//! Other nodes over HTTP (`/fed/v1`). Signed reads travel in the `x-agency-*` headers.
use agency_core::funding_overview::PeerFunding;
use agency_core::ports::{DefinitionAccess, PeerError, Peers, ViewRead};
use agency_core::read_auth::ReadAuth;
use agency_proto::about::About;
use agency_proto::activity::Activity;
use agency_proto::effort::Effort;
use agency_proto::evaluation::Evaluation;
use agency_proto::org::{SignedOrg, Versions};
use agency_proto::root_change::{PendingRootAnswer, RootAnswer};
use agency_proto::tickets::Tickets;
use agency_proto::{DeviceChange, Envelope, JoinRequest, Signed, TokenUsage};
use async_trait::async_trait;
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::time::Duration;

pub const ACCOUNT: &str = "x-agency-account";
pub const DATE: &str = "x-agency-date";
pub const SIGNATURE: &str = "x-agency-signature";
/// The id of the node a read is made for, present only when the signature covers it.
pub const AUDIENCE: &str = "x-agency-audience";

pub fn read_headers(auth: &ReadAuth) -> Vec<(&'static str, String)> {
    let mut headers = vec![
        (ACCOUNT, auth.account.clone()),
        (DATE, auth.date.clone()),
        (SIGNATURE, auth.signature.clone()),
    ];
    headers.extend(auth.audience.clone().map(|audience| (AUDIENCE, audience)));
    headers
}

/// How long one request to another node is waited for.
pub const TIMEOUT: Duration = Duration::from_secs(8);

pub struct HttpPeers {
    http: reqwest::Client,
    reached_at: Vec<(String, String)>,
}

impl HttpPeers {
    pub fn new() -> reqwest::Result<Self> {
        Ok(Self {
            http: reqwest::Client::builder()
                .user_agent(crate::USER_AGENT)
                // Others choose where this node sends (team places, invite links, team domains); a
                // redirect would send its requests, and their headers, somewhere else.
                .redirect(reqwest::redirect::Policy::none())
                .timeout(TIMEOUT)
                .build()?,
            reached_at: Vec::new(),
        })
    }

    /// Sends what is meant for the node at the first origin of a pair to the second: a test's node keeps a URL
    /// that repeats on every run while it listens on a port the system hands out. Only the connection changes;
    /// what is signed for the node still names the first.
    pub fn reaching(self, reached_at: Vec<(String, String)>) -> Self {
        Self { reached_at, ..self }
    }

    fn url(&self, node: &str, path: &str) -> String {
        let node = self
            .reached_at
            .iter()
            .find(|(named, _)| named == node)
            .map_or(node, |(_, actual)| actual.as_str());
        format!("{node}{path}")
    }

    /// Sends `request`; an error names the node's origin as it was asked for, not where the connection went.
    async fn send(&self, request: reqwest::RequestBuilder) -> reqwest::Result<reqwest::Response> {
        request.send().await.map_err(|error| self.as_named(error))
    }

    fn as_named(&self, error: reqwest::Error) -> reqwest::Error {
        let Some(sent_to) = error.url().map(reqwest::Url::to_string) else {
            return error;
        };
        let named = self.reached_at.iter().find_map(|(named, actual)| {
            let rest = sent_to.strip_prefix(actual.as_str())?;
            rest.starts_with('/').then(|| format!("{named}{rest}"))
        });
        match named.and_then(|named| reqwest::Url::parse(&named).ok()) {
            Some(url) => error.with_url(url),
            None => error,
        }
    }
}

fn unreachable(error: impl std::fmt::Display) -> PeerError {
    PeerError::Unreachable(error.to_string())
}

/// The most this node reads of another node's answer. Another node is chosen by others (an org's root
/// places teams at any origin), so its answers are bounded before they are parsed or kept.
pub const MAX_ANSWER_BYTES: usize = 2 * 1024 * 1024;

/// The answer's body, refused once it is longer than `MAX_ANSWER_BYTES`.
async fn capped_body(mut response: reqwest::Response) -> Result<Vec<u8>, PeerError> {
    let too_long = || {
        unreachable(format!(
            "the answer is longer than {MAX_ANSWER_BYTES} bytes"
        ))
    };
    if response
        .content_length()
        .is_some_and(|length| length > MAX_ANSWER_BYTES as u64)
    {
        return Err(too_long());
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(unreachable)? {
        if body.len() + chunk.len() > MAX_ANSWER_BYTES {
            return Err(too_long());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// What a tag may be: an opaque token of letters, digits, `-` and `_`, at most 128 characters, that can sit in a quoted
/// header value (the node's own are 64 hex characters).
fn is_tag(tag: &str) -> bool {
    (1..=128).contains(&tag.len())
        && tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The most characters of another node's own words that this node keeps of a refusal.
const MOST_REFUSAL_CHARACTERS: usize = 200;

/// Another node's own words about a refusal, as one printable line of at most `MOST_REFUSAL_CHARACTERS` characters (an
/// ellipsis marks a cut). It is kept as the replica's error and relayed in refusals, and clients draw it inside their
/// own sentences, so a line break or a character that reorders text must not reach them.
fn shown(text: &str) -> String {
    let printable = agency_proto::org::printable(text);
    match printable.char_indices().nth(MOST_REFUSAL_CHARACTERS) {
        Some((end, _)) => format!("{}…", &printable[..end]),
        None => printable,
    }
}

/// Where an answer stopped being what was asked for. The parser's own words are left out: they quote the other node's
/// values as they came (an unknown variant, an unknown field), and that is its text, unbounded, in this node's error.
fn unreadable(status: reqwest::StatusCode, error: &serde_json::Error) -> String {
    format!(
        "unreadable answer ({status}) at line {} column {}",
        error.line(),
        error.column()
    )
}

/// A 2xx answer parsed as `T`; otherwise the status and the answer's `error` text.
async fn answer<T: DeserializeOwned>(
    sent: reqwest::Result<reqwest::Response>,
) -> Result<T, PeerError> {
    let response = sent.map_err(unreachable)?;
    let status = response.status();
    let bytes = capped_body(response).await?;
    if status.is_success() {
        return serde_json::from_slice(&bytes)
            .map_err(|error| unreachable(unreadable(status, &error)));
    }
    let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
    let message = body["error"]
        .as_str()
        .map_or_else(|| status.to_string(), shown);
    Err(PeerError::Status {
        status: status.as_u16(),
        message,
    })
}

/// The root's node's answer to a join or a device change: the version it signed (`200`), or the handle of
/// the change it holds for its owner (`202`). The two shapes have no field in common.
#[derive(serde::Deserialize)]
#[serde(untagged)]
enum RootWire {
    Pending(PendingRootAnswer),
    Signed(Box<SignedOrg>),
}

impl RootWire {
    fn into_answer(self) -> RootAnswer {
        match self {
            Self::Pending(pending) => RootAnswer::Pending(pending),
            Self::Signed(doc) => RootAnswer::Signed(doc),
        }
    }
}

impl HttpPeers {
    async fn post<B: Serialize + Sync, T: DeserializeOwned>(
        &self,
        node: &str,
        path: &str,
        body: &B,
    ) -> Result<T, PeerError> {
        answer(
            self.send(self.http.post(self.url(node, path)).json(body))
                .await,
        )
        .await
    }

    async fn get_signed<T: DeserializeOwned>(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<T, PeerError> {
        let mut request = self.http.get(self.url(node, path));
        for (name, value) in read_headers(auth) {
            request = request.header(name, value);
        }
        answer(self.send(request).await).await
    }
}

#[async_trait]
impl Peers for HttpPeers {
    async fn get_view(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
        have: Option<&str>,
    ) -> Result<ViewRead, PeerError> {
        let mut request = self.http.get(self.url(node, path));
        for (name, value) in read_headers(auth) {
            request = request.header(name, value);
        }
        if let Some(tag) = have.filter(|tag| is_tag(tag)) {
            request = request.header(reqwest::header::IF_NONE_MATCH, format!("\"{tag}\""));
        }
        let response = self.send(request).await.map_err(unreachable)?;
        if response.status() == reqwest::StatusCode::NOT_MODIFIED {
            return Ok(ViewRead::Unchanged);
        }
        let tag = response
            .headers()
            .get(reqwest::header::ETAG)
            .and_then(|value| value.to_str().ok())
            .map(|value| value.trim_matches('"'))
            .filter(|tag| is_tag(tag))
            .map(str::to_owned);
        let answer = answer(Ok(response)).await?;
        Ok(ViewRead::Answer {
            answer: Box::new(answer),
            tag,
        })
    }

    async fn get_usage(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<TokenUsage, PeerError> {
        self.get_signed(node, path, auth).await
    }

    async fn get_activity(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Activity, PeerError> {
        self.get_signed(node, path, auth).await
    }

    async fn get_conversations(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<agency_proto::conversation::ConversationFeed, PeerError> {
        self.get_signed(node, path, auth).await
    }

    async fn get_about(&self, node: &str, path: &str, auth: &ReadAuth) -> Result<About, PeerError> {
        self.get_signed(node, path, auth).await
    }

    async fn get_funding(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<PeerFunding, PeerError> {
        self.get_signed(node, path, auth).await
    }

    async fn get_evaluation(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Evaluation, PeerError> {
        self.get_signed(node, path, auth).await
    }

    async fn get_effort(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Effort, PeerError> {
        self.get_signed(node, path, auth).await
    }

    async fn get_tickets(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Tickets, PeerError> {
        self.get_signed(node, path, auth).await
    }

    async fn get_definition(
        &self,
        node: &str,
        path: &str,
        access: &DefinitionAccess,
    ) -> Result<SignedOrg, PeerError> {
        match access {
            DefinitionAccess::Signed(auth) => self.get_signed(node, path, auth).await,
            DefinitionAccess::InviteCode(code) => {
                answer(
                    self.send(self.http.get(self.url(node, path)).query(&[("code", code)]))
                        .await,
                )
                .await
            }
        }
    }

    async fn get_versions(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Versions, PeerError> {
        self.get_signed(node, path, auth).await
    }

    async fn post_envelope(
        &self,
        node: &str,
        path: &str,
        envelope: &Signed<Envelope>,
    ) -> Result<(), PeerError> {
        let _: serde_json::Value = self.post(node, path, envelope).await?;
        Ok(())
    }

    async fn post_message(
        &self,
        node: &str,
        path: &str,
        message: &Signed<agency_proto::Message>,
    ) -> Result<(), PeerError> {
        let _: serde_json::Value = self.post(node, path, message).await?;
        Ok(())
    }

    async fn post_agent_notice(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<(), PeerError> {
        let mut request = self.http.post(self.url(node, path));
        for (name, value) in read_headers(auth) {
            request = request.header(name, value);
        }
        let _: serde_json::Value = answer(self.send(request).await).await?;
        Ok(())
    }

    async fn get_agent_message(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<agency_proto::agent_message::MessageFromAgent, PeerError> {
        self.get_signed(node, path, auth).await
    }

    async fn get_agent_message_copies(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<agency_core::agent_messages::TeamCopies, PeerError> {
        self.get_signed(node, path, auth).await
    }

    async fn post_definition(
        &self,
        node: &str,
        path: &str,
        doc: &SignedOrg,
    ) -> Result<(), PeerError> {
        let _: serde_json::Value = self.post(node, path, doc).await?;
        Ok(())
    }

    async fn post_unit_version(
        &self,
        node: &str,
        path: &str,
        doc: &SignedOrg,
    ) -> Result<SignedOrg, PeerError> {
        self.post::<_, SignedOrg>(node, path, doc).await
    }

    async fn post_device_change(
        &self,
        node: &str,
        path: &str,
        change: &Signed<DeviceChange>,
    ) -> Result<RootAnswer, PeerError> {
        self.post::<_, RootWire>(node, path, change)
            .await
            .map(RootWire::into_answer)
    }

    async fn post_join(
        &self,
        node: &str,
        path: &str,
        request: &Signed<JoinRequest>,
    ) -> Result<RootAnswer, PeerError> {
        self.post::<_, RootWire>(node, path, request)
            .await
            .map(RootWire::into_answer)
    }

    async fn get_join(&self, node: &str, path: &str) -> Result<RootAnswer, PeerError> {
        answer::<RootWire>(self.send(self.http.get(self.url(node, path))).await)
            .await
            .map(RootWire::into_answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reaching() -> HttpPeers {
        let pairs = vec![(
            "http://127.0.0.1:7701".to_owned(),
            "http://127.0.0.1:41000".to_owned(),
        )];
        HttpPeers::new().unwrap().reaching(pairs)
    }

    #[test]
    fn a_named_node_is_connected_to_where_it_listens_and_any_other_where_it_is_named() {
        let peers = reaching();
        assert_eq!(
            peers.url("http://127.0.0.1:7701", "/fed/v1/x"),
            "http://127.0.0.1:41000/fed/v1/x"
        );
        assert_eq!(
            peers.url("http://127.0.0.1:7702", "/fed/v1/x"),
            "http://127.0.0.1:7702/fed/v1/x"
        );
    }

    #[tokio::test]
    async fn an_error_names_the_node_as_it_was_asked_for() {
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = closed.local_addr().unwrap().port();
        drop(closed);
        let listens_at = format!("http://127.0.0.1:{port}");
        let named = "http://127.0.0.1:7701".to_owned();
        let peers = HttpPeers::new()
            .unwrap()
            .reaching(vec![(named.clone(), listens_at.clone())]);
        let sent = peers.send(peers.http.get(peers.url(&named, "/a"))).await;
        let error = sent.unwrap_err().to_string();
        assert!(error.contains("http://127.0.0.1:7701/a"), "{error}");
        assert!(!error.contains(&listens_at), "{error}");
    }

    #[tokio::test]
    async fn an_error_for_another_port_that_begins_the_same_keeps_its_url() {
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = closed.local_addr().unwrap().port();
        drop(closed);
        let shorter = format!(
            "http://127.0.0.1:{}",
            &port.to_string()[..port.to_string().len() - 1]
        );
        let peers = HttpPeers::new()
            .unwrap()
            .reaching(vec![("http://127.0.0.1:1".to_owned(), shorter)]);
        let asked = format!("http://127.0.0.1:{port}");
        let sent = peers.send(peers.http.get(format!("{asked}/a"))).await;
        let error = sent.unwrap_err().to_string();
        assert!(error.contains(&format!("{asked}/a")), "{error}");
    }
}
