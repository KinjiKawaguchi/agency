//! Other nodes over HTTP (`/fed/v1`). Signed reads travel in the `x-agency-*` headers.
use crate::peer_routes::PeerRoutes;
use crate::public_address::{direct, system_lookup, Lookup};
use crate::web_push::network::{NoAddress, PublicOnly};
use agency_core::funding_overview::PeerFunding;
use agency_core::ports::{DefinitionAccess, PeerError, Peers, ViewRead};
use agency_core::read_auth::ReadAuth;
use agency_proto::about::About;
use agency_proto::activity::Activity;
use agency_proto::effort::Effort;
use agency_proto::evaluation::Evaluation;
use agency_proto::org::{SignedOrg, Versions};
use agency_proto::public_address::names_a_local_place;
use agency_proto::refusal::RefusalCode;
use agency_proto::request_talk::RequestsInTalk;
use agency_proto::root_change::{PendingRootAnswer, RootAnswer};
use agency_proto::tickets::Tickets;
use agency_proto::timeline::Timelines;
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
/// The invite code of a joiner reading the org definition: a header, never the query string, which proxies and logs keep.
pub const INVITE_CODE: &str = "x-agency-invite-code";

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
/// How long a connection to another node is waited for: less than the whole request, so that a machine that is off is
/// told from a node that was given the request and did not answer (`PeerError::may_have_acted`).
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

pub struct HttpPeers {
    http: reqwest::Client,
    /// Whether this node connects to an origin that is not on the public internet (`federation.allowLocalOrigins`).
    allows_local: bool,
    routes: PeerRoutes,
}

impl HttpPeers {
    /// A client for other nodes. Unless `allows_local`, it connects only to public addresses: an origin that spells a
    /// local place is refused before a request is made, and a name is refused after it is resolved when any address it
    /// got is not public (`public_address`), through no proxy, which would resolve it again, past the check.
    pub fn new(allows_local: bool) -> reqwest::Result<Self> {
        Self::resolving_with(allows_local, system_lookup())
    }

    /// As `new`, resolving names with `lookup` (a stand-in in a test).
    pub fn resolving_with(allows_local: bool, lookup: Lookup) -> reqwest::Result<Self> {
        let builder = reqwest::Client::builder()
            .user_agent(crate::USER_AGENT)
            // Others choose where this node sends (team places, invite links, team domains); a
            // redirect would send its requests, and their headers, somewhere else.
            .redirect(reqwest::redirect::Policy::none())
            .timeout(TIMEOUT)
            .connect_timeout(CONNECT_TIMEOUT);
        let builder = if allows_local {
            builder.dns_resolver(std::sync::Arc::new(AnyAddress(lookup)))
        } else {
            direct(builder).dns_resolver(std::sync::Arc::new(PublicOnly::new(lookup)))
        };
        Ok(Self {
            http: builder.build()?,
            allows_local,
            routes: PeerRoutes::default(),
        })
    }

    /// The same, connecting as `routes` say: only the node's tests have any (`PeerRoutes`).
    pub fn routed(self, routes: PeerRoutes) -> Self {
        Self { routes, ..self }
    }

    /// The address of `path` on `node`, or why this node does not connect to `node`.
    fn url(&self, node: &str, path: &str) -> Result<String, PeerError> {
        if !self.allows_local && names_a_local_place(node) {
            return Err(PeerError::NotConnected(
                "its origin is not an address on the public internet".to_owned(),
            ));
        }
        Ok(self.routes.url(node, path))
    }
}

/// Resolves a name with `lookup` and connects to whatever it answers: a node that allows local origins.
struct AnyAddress(Lookup);

impl reqwest::dns::Resolve for AnyAddress {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let lookup = self.0.clone();
        Box::pin(async move {
            let addresses = lookup(name.as_str().to_owned(), 0)
                .await
                .map_err(|_| NoAddress("the name does not resolve"))?;
            let addresses: reqwest::dns::Addrs = Box::new(addresses.into_iter());
            Ok(addresses)
        })
    }
}

/// A request that did not go through. The URL is left out of the words: it holds the org and the path, it is shown in
/// a log, a command's message, and the last error of a parcel that a guest reads, and the caller already names the node.
fn unsent(error: reqwest::Error) -> PeerError {
    let has_no_address =
        std::iter::successors(std::error::Error::source(&error), |one| one.source())
            .any(|one| one.is::<NoAddress>());
    let is_unopened = error.is_connect();
    let words = error.without_url().to_string();
    match (has_no_address, is_unopened) {
        (true, _) => PeerError::NotConnected(words),
        (false, true) => PeerError::Unopened(words),
        (false, false) => PeerError::Unreachable(words),
    }
}

/// An answer that began and broke off.
fn broken_off(error: reqwest::Error) -> PeerError {
    PeerError::Unread(error.without_url().to_string())
}

/// The most this node reads of another node's answer. Another node is chosen by others (an org's root
/// places teams at any origin), so its answers are bounded before they are parsed or kept.
pub const MAX_ANSWER_BYTES: usize = 2 * 1024 * 1024;

/// The answer's body, refused once it is longer than `MAX_ANSWER_BYTES`.
async fn capped_body(mut response: reqwest::Response) -> Result<Vec<u8>, PeerError> {
    let too_long = || {
        PeerError::Unread(format!(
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
    while let Some(chunk) = response.chunk().await.map_err(broken_off)? {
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
    let response = sent.map_err(unsent)?;
    let status = response.status();
    let bytes = capped_body(response).await?;
    if status.is_success() {
        return serde_json::from_slice(&bytes)
            .map_err(|error| PeerError::Unread(unreadable(status, &error)));
    }
    Err(failure_of(status, &bytes))
}

/// What an answer that is not a 2xx says. A node writes `{ "error": <text> }` with each of its own 5xx
/// (`server::own_errors`), so a 5xx without it is a proxy's, or a tunnel's, in front of a node that did not answer.
/// Any other status is taken as the node's whatever its body is: a refusal ends what was asked, and waiting for
/// another answer would not.
fn failure_of(status: reqwest::StatusCode, bytes: &[u8]) -> PeerError {
    let body: serde_json::Value = serde_json::from_slice(bytes).unwrap_or_default();
    let said = body["error"].as_str();
    if status.is_server_error() && said.is_none() {
        return PeerError::Unreachable(format!(
            "no answer of the node's own ({})",
            status.as_u16()
        ));
    }
    PeerError::Status {
        status: status.as_u16(),
        message: said.map_or_else(|| status.to_string(), shown),
        code: body["code"].as_str().and_then(RefusalCode::parse),
    }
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
            self.http
                .post(self.url(node, path)?)
                .json(body)
                .send()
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
        let mut request = self.http.get(self.url(node, path)?);
        for (name, value) in read_headers(auth) {
            request = request.header(name, value);
        }
        answer(request.send().await).await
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
        let mut request = self.http.get(self.url(node, path)?);
        for (name, value) in read_headers(auth) {
            request = request.header(name, value);
        }
        if let Some(tag) = have.filter(|tag| is_tag(tag)) {
            request = request.header(reqwest::header::IF_NONE_MATCH, format!("\"{tag}\""));
        }
        let response = request.send().await.map_err(unsent)?;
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

    async fn get_timelines(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Timelines, PeerError> {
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

    async fn get_convergence(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<agency_core::convergence::PeerConvergence, PeerError> {
        self.get_signed(node, path, auth).await
    }

    async fn get_requests_in_talk(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<RequestsInTalk, PeerError> {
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
                    self.http
                        .get(self.url(node, path)?)
                        .header(INVITE_CODE, code)
                        .send()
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
        let mut request = self.http.post(self.url(node, path)?);
        for (name, value) in read_headers(auth) {
            request = request.header(name, value);
        }
        let _: serde_json::Value = answer(request.send().await).await?;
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
    ) -> Result<RootAnswer, PeerError> {
        self.post::<_, RootWire>(node, path, doc)
            .await
            .map(RootWire::into_answer)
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
        answer::<RootWire>(self.http.get(self.url(node, path)?).send().await)
            .await
            .map(RootWire::into_answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn status() -> impl Strategy<Value = reqwest::StatusCode> {
        (300u16..600).prop_map(|status| reqwest::StatusCode::from_u16(status).unwrap())
    }

    /// What proxies do write: JSON, with an `error` that is no text or with none.
    #[test]
    fn a_5xx_in_json_without_the_node_s_words_is_no_answer() {
        let bodies = [
            r#"{"error":{"code":502}}"#,
            r#"{"error":null}"#,
            r#"{"message":"bad gateway"}"#,
            "[]",
        ];
        for body in bodies {
            let failure = failure_of(reqwest::StatusCode::BAD_GATEWAY, body.as_bytes());
            let no_answer = PeerError::Unreachable("no answer of the node's own (502)".into());
            assert_eq!(failure, no_answer, "{body}");
        }
    }

    proptest! {
        /// Whatever stands in front of a node writes, a 5xx that is not a node's refusal is no answer of the node's, and
        /// none of its text is kept.
        #[test]
        fn a_5xx_that_no_node_wrote_is_no_answer(status in status(), body in "[a-zA-Z<>{}\\[\\]\": ,]{0,80}") {
            prop_assume!(serde_json::from_str::<serde_json::Value>(&body).map_or(true, |body| !body["error"].is_string()));
            let failure = failure_of(status, body.as_bytes());
            let code = status.as_u16();
            if code >= 500 {
                prop_assert_eq!(failure, PeerError::Unreachable(format!("no answer of the node's own ({code})")));
            } else {
                prop_assert_eq!(failure, PeerError::Status { status: code, message: status.to_string(), code: None });
            }
        }

        /// A node's own refusal is its answer, by every status.
        #[test]
        fn a_refusal_with_words_is_the_node_s(status in status(), said in "[ -~]{0,80}") {
            let body = serde_json::json!({ "error": said }).to_string();
            prop_assert_eq!(
                failure_of(status, body.as_bytes()),
                PeerError::Status { status: status.as_u16(), message: said, code: None }
            );
        }
    }
}
