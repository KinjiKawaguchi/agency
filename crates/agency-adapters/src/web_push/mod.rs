//! Web Push to the owner's browsers (RFC 8030, 8291, 8292). Each message is encrypted to one browser and
//! signed with the node's VAPID key; the browser's push service, which the browser chose, carries it. The
//! node sends only where `check_endpoint` allows, never follows a redirect, never connects to an address
//! that is not on the public internet, and sends no credentials besides the VAPID header.
mod ece;
mod fit;
pub(crate) mod network;
mod vapid;

use crate::public_address::{direct, system_lookup};
use crate::push_facts::recovery_facts;
use agency_core::config::WebPushConfig;
use agency_core::notice::{approved_text, recovery_text, root_change_text, shortened, unit_text};
use agency_core::ports::{Clock, Notifier};
use agency_core::push::{Notice, NoticeKind, PushError};
use agency_core::web_push::{check_endpoint, WebSubscription};
use agency_proto::client::{PushToken, VapidKey};
use agency_proto::refusal::RefusalCode;
use async_trait::async_trait;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use base64::Engine;
use hkdf::Hkdf;
use p256::elliptic_curve::Generate;
use serde_json::{json, Value};
use sha2::Sha256;
use std::path::Path;
use std::sync::Arc;
use time::{OffsetDateTime, UtcOffset};
use vapid::Vapid;

/// How long a push service keeps a message for a browser that is off.
const TTL_SECONDS: &str = "3600";
/// A title or a label longer than this is cut, so a message always fits the one record.
const TEXT_CHARS: usize = 200;
/// The most octets of the body of a notice that names changes one by one, of a unit or of what waits for the root key:
/// more than the core puts in it. `fit` shortens it where the one length every message has holds less.
const CHANGES_BODY_OCTETS: usize = 900;

pub struct WebPush {
    http: reqwest::Client,
    vapid: Vapid,
    subject: String,
    extra_hosts: Vec<String>,
    clock: Arc<dyn Clock>,
    /// Only a test of this module sets it: the endpoint is then not checked and the address not filtered,
    /// so that a local server can stand for a push service.
    is_open_for_tests: bool,
}

/// The HTTP client of the node, from `builder`: no redirect and no proxy (`public_address::direct`), `https` only,
/// names resolved to public addresses only. A test that needs a local server to stand for a push service asks for one
/// with none of the last two.
fn client(
    builder: reqwest::ClientBuilder,
    is_open_for_tests: bool,
) -> Result<reqwest::Client, String> {
    let builder = direct(builder)
        .user_agent(crate::USER_AGENT)
        .timeout(std::time::Duration::from_secs(10));
    let builder = if is_open_for_tests {
        builder
    } else {
        builder
            .https_only(true)
            .dns_resolver(Arc::new(network::PublicOnly::new(system_lookup())))
    };
    builder.build().map_err(|error| error.to_string())
}

/// Whether a subscription's keys are a browser's: `p256dh` a point on P-256 (65 octets), `auth` 16 octets,
/// both base64url. Checked when the subscription is registered, so a key that no message can ever be
/// encrypted to is refused then and not at the first send.
pub fn check_keys(p256dh: &str, auth: &str) -> Result<(), String> {
    // RFC 8291's key info is made of the uncompressed points (65 octets, 0x04 first); `from_sec1_bytes` takes a compressed one too.
    let point = B64
        .decode(p256dh)
        .ok()
        .filter(|bytes| bytes.len() == 65 && bytes.first() == Some(&0x04))
        .and_then(|bytes| p256::PublicKey::from_sec1_bytes(&bytes).ok());
    let is_secret = B64.decode(auth).is_ok_and(|bytes| bytes.len() == 16);
    if point.is_none() || !is_secret {
        return Err(
            "p256dh is not an uncompressed point of P-256 or auth is not 16 octets".to_owned(),
        );
    }
    Ok(())
}

impl WebPush {
    /// Reads the node's VAPID key from `key_path`, or makes it. `subject` is the contact a push service may
    /// reach the node's operator at.
    pub fn new(
        config: &WebPushConfig,
        default_subject: String,
        key_path: &Path,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, String> {
        Ok(Self {
            http: client(reqwest::Client::builder(), false)?,
            vapid: Vapid::load_or_create(key_path)?,
            subject: config.subject.clone().unwrap_or(default_subject),
            extra_hosts: config.extra_hosts.clone(),
            clock,
            is_open_for_tests: false,
        })
    }

    #[cfg(test)]
    fn for_tests(clock: Arc<dyn Clock>) -> Self {
        Self {
            http: client(reqwest::Client::builder(), true).unwrap(),
            vapid: Vapid::new(p256::SecretKey::from_slice(&[5u8; 32]).unwrap()),
            subject: "mailto:ops@acme.example".to_owned(),
            extra_hosts: vec![],
            clock,
            is_open_for_tests: true,
        }
    }
}

fn cut(text: &str) -> String {
    text.chars().take(TEXT_CHARS).collect()
}

/// `text` in at most `most` octets, cut at a character.
fn cut_octets(text: &str, most: usize) -> String {
    let mut end = most.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

/// A reference of a request, a decision or an agent (`talkWith`) is a string a runtime chose: it travels, and builds an address and a tag in the
/// browser, only when it is a plain identifier (letters, digits, `.`, `_`, `-`, at most 200). Anything else is left out, and the
/// notification then opens the desk.
fn is_plain(text: &str) -> bool {
    (1..=200).contains(&text.len())
        && text != "."
        && text != ".."
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

pub(crate) fn identified(mut agency: Value, key: &str, reference: &str) -> Value {
    if let (true, Some(object)) = (is_plain(reference), agency.as_object_mut()) {
        object.insert(key.to_owned(), Value::String(reference.to_owned()));
    }
    agency
}

/// What the browser's worker is told, as the iPhone's payload is: the `agency` keys it opens the notice
/// with and the badge, and the text only when the node has it (`hideTitles` leaves it out). A request has
/// a `label` (the team's) and a `detail` (its title, `shortened`), which the worker puts in the body after a title of its own; a device, a refused decision or a reply has a `detail`
/// (the device's label, the decision's title, the agent's label), which the worker puts after wording of its own.
/// A reply never carries the reply's text.
pub fn payload(notice: &Notice) -> Value {
    let notice = &notice.printable();
    let (agency, text) = match &notice.kind {
        NoticeKind::Request {
            org,
            team,
            request,
            team_label,
            title,
        } => (
            identified(json!({ "org": org, "team": team }), "request", request),
            match (team_label, title) {
                (Some(label), Some(title)) => {
                    json!({ "label": cut(label), "detail": shortened(title) })
                }
                _ => json!({}),
            },
        ),
        NoticeKind::Device { label, .. } => (
            json!({ "type": "device" }),
            json!({ "detail": label.as_deref().map(cut) }),
        ),
        NoticeKind::Decision {
            org,
            team,
            id,
            title,
            is_outcome_unknown,
        } => (
            identified(
                if *is_outcome_unknown {
                    json!({ "type": "decision", "org": org, "team": team, "code": RefusalCode::EnvelopeCutShort.as_str() })
                } else {
                    json!({ "type": "decision", "org": org, "team": team })
                },
                "id",
                id,
            ),
            json!({ "detail": title.as_deref().map(cut) }),
        ),
        NoticeKind::RootApproved {
            org,
            id,
            device,
            version,
            what,
            is_known,
        } => {
            let (title, body) = approved_text(org, device, what.as_deref(), *is_known);
            (
                json!({ "type": "approved", "org": org, "id": id, "device": device, "version": version }),
                json!({ "title": cut(&title), "body": cut(&body) }),
            )
        }
        NoticeKind::Recovery {
            org,
            started_at,
            takes_effect_at,
        } => {
            let (title, body) = recovery_text(org, takes_effect_at.as_deref());
            (
                recovery_facts(org, started_at.as_ref(), takes_effect_at.as_ref()),
                json!({ "title": cut(&title), "body": cut(&body) }),
            )
        }
        NoticeKind::RootChange {
            org,
            id,
            what,
            waiting,
        } => {
            let (title, body) = root_change_text(org, what.as_deref());
            (
                json!({ "type": "root", "org": org, "id": id, "waiting": waiting }),
                json!({ "title": cut(&title), "body": cut_octets(&body, CHANGES_BODY_OCTETS) }),
            )
        }
        NoticeKind::Reply {
            org,
            team,
            talk_with,
            label,
            ..
        } => (
            identified(
                json!({ "type": "reply", "org": org, "team": team }),
                "talkWith",
                talk_with,
            ),
            json!({ "detail": label.as_deref().map(cut) }),
        ),
        NoticeKind::Rule {
            org,
            unit,
            plugin,
            label,
            ..
        } => (
            crate::push_facts::rule_facts(org, unit, plugin),
            json!({ "detail": label.as_deref().map(cut) }),
        ),
        NoticeKind::Unit {
            org,
            unit,
            agent,
            label,
            what,
            is_removal,
        } => {
            let (title, body) = unit_text(
                org,
                unit,
                agent,
                label.as_deref(),
                what.as_deref(),
                *is_removal,
            );
            (
                crate::push_facts::unit_facts(org, unit, agent, *is_removal),
                json!({ "title": cut(&title), "body": cut_octets(&body, CHANGES_BODY_OCTETS) }),
            )
        }
        NoticeKind::TeamNode {
            org,
            team,
            label,
            teams,
            is_back,
        } => (
            crate::apns::team_node_facts(org, team, *teams, *is_back),
            json!({ "detail": label.as_deref().map(cut) }),
        ),
    };
    let mut message = json!({ "agency": agency, "badge": notice.badge });
    if let (Some(all), Some(extra)) = (message.as_object_mut(), text.as_object()) {
        all.extend(
            extra
                .iter()
                .filter(|(_, value)| !value.is_null())
                .map(|(k, v)| (k.clone(), v.clone())),
        );
    }
    message
}

/// The notice's message as a browser gets it, in at most `ece::PADDED_MESSAGE` octets; `None` when its facts alone are
/// longer.
pub fn message(notice: &Notice) -> Option<String> {
    fit::fitted(&payload(notice), notice.counted_rest(), ece::PADDED_MESSAGE)
}

/// What a topic's HKDF info starts with, so that it is no other function of the subscription's secret (RFC 8291's
/// keys are derived with infos of their own).
const TOPIC_INFO: &[u8] = b"agency web push topic\0";

/// A topic of 24 base64url characters that names the notice for one subscription on one UTC day, so that its push
/// service replaces an earlier message about the same thing. It is keyed with the subscription's `auth` secret, which
/// the browser shares with the node and never with its push service (RFC 8291): the service, which reads the topic in
/// the clear, cannot compute it from the org's, team's, or unit's names, and the header does not link one notice
/// across two subscriptions. The day (`YYYY-MM-DD`, 10 octets) in the info gives the same thing another topic each
/// day; a message lives an hour (`TTL_SECONDS`), so only a pair sent across midnight UTC is not replaced.
fn topic(auth: &[u8], now: OffsetDateTime, notice: &Notice) -> String {
    let day = now.to_offset(UtcOffset::UTC).date();
    let day = format!(
        "{:04}-{:02}-{:02}",
        day.year(),
        u8::from(day.month()),
        day.day()
    );
    let key = Hkdf::<Sha256>::new(None, auth);
    let mut topic = [0u8; 18];
    key.expand_multi_info(
        &[TOPIC_INFO, day.as_bytes(), notice.collapse_id().as_bytes()],
        &mut topic,
    )
    .expect("18 octets is within what HKDF-SHA-256 gives");
    B64.encode(topic)
}

fn urgency(notice: &Notice) -> &'static str {
    match notice.kind {
        NoticeKind::Request { .. } => "high",
        _ => "normal",
    }
}

/// The scheme and host of an endpoint (its origin, which is the audience of the VAPID header).
fn origin(endpoint: &str) -> String {
    let (scheme, rest) = endpoint.split_once("://").unwrap_or(("https", endpoint));
    format!("{scheme}://{}", rest.split('/').next().unwrap_or(rest))
}

/// A subscription's keys as octets. Keys that do not decode make the subscription gone: no message will ever be taken
/// by it.
struct Keys {
    p256dh: Vec<u8>,
    auth: Vec<u8>,
}

impl Keys {
    fn of(subscription: &WebSubscription) -> Result<Self, PushError> {
        match (
            B64.decode(&subscription.p256dh),
            B64.decode(&subscription.auth),
        ) {
            (Ok(p256dh), Ok(auth)) => Ok(Self { p256dh, auth }),
            _ => Err(PushError::Gone),
        }
    }
}

impl WebPush {
    fn endpoint(&self, subscription: &WebSubscription) -> Result<String, PushError> {
        if self.is_open_for_tests {
            return Ok(subscription.endpoint.clone());
        }
        check_endpoint(&subscription.endpoint, &self.extra_hosts).map_err(|_| PushError::Gone)
    }

    /// The encrypted body of the notice for one subscription, of `ece::BODY_LEN` octets whatever the notice. Keys
    /// that cannot be a browser's make the subscription gone: no message will ever be taken by it.
    fn body(&self, keys: &Keys, notice: &Notice) -> Result<Vec<u8>, PushError> {
        let mut salt = [0u8; 16];
        getrandom::fill(&mut salt).expect("the operating system gives random bytes");
        let secret = p256::SecretKey::generate();
        let message = message(notice)
            .ok_or_else(|| PushError::Failed("a push message is too long".to_owned()))?;
        ece::encrypt(
            message.as_bytes(),
            ece::PADDED_MESSAGE,
            &keys.p256dh,
            &keys.auth,
            &secret,
            salt,
        )
        .map_err(|error| match error {
            ece::EceError::BadSubscriptionKeys => PushError::Gone,
            ece::EceError::TooLong => PushError::Failed("a push message is too long".to_owned()),
        })
    }
}

/// How many subscriptions are sent to at once: a push service that is slow (each is given 10 seconds) must not hold the others.
const AT_ONCE: usize = 4;

impl WebPush {
    pub fn key(&self) -> VapidKey {
        VapidKey {
            public_key: self.vapid.public_key().to_owned(),
            key_id: self.vapid.key_id().to_owned(),
        }
    }

    /// Sends one notice to one subscription. 404 and 410 say the browser unsubscribed; a subscription the
    /// node would no longer send to, or whose keys are not a browser's, is gone as well.
    pub async fn send(
        &self,
        subscription: &WebSubscription,
        notice: &Notice,
    ) -> Result<(), PushError> {
        let endpoint = self.endpoint(subscription)?;
        let keys = Keys::of(subscription)?;
        let body = self.body(&keys, notice)?;
        let now = self.clock.now();
        let host = origin(&endpoint);
        let authorization = self
            .vapid
            .authorization(&host, &self.subject, now.unix_timestamp());
        let response = self
            .http
            .post(&endpoint)
            .header("authorization", authorization)
            .header("content-encoding", "aes128gcm")
            .header("content-type", "application/octet-stream")
            .header("ttl", TTL_SECONDS)
            .header("urgency", urgency(notice))
            .header("topic", topic(&keys.auth, now, notice))
            .body(body)
            .send()
            .await
            .map_err(|_| PushError::Failed(format!("{host} is unreachable")))?;
        match response.status().as_u16() {
            200..=299 => Ok(()),
            404 | 410 => Err(PushError::Gone),
            status => Err(PushError::Failed(format!("{host} answered {status}"))),
        }
    }
}

impl WebPush {
    /// Sends one notice to each subscription, a few at once, and gives the answers in the order of the subscriptions.
    pub async fn send_many(
        &self,
        subscriptions: &[WebSubscription],
        notice: &Notice,
    ) -> Vec<Result<(), PushError>> {
        use futures_util::stream::{self, StreamExt};
        let mut answers: Vec<(usize, Result<(), PushError>)> = stream::iter(0..subscriptions.len())
            .map(|index| async move { (index, self.send(&subscriptions[index], notice).await) })
            .buffer_unordered(AT_ONCE)
            .collect()
            .await;
        answers.sort_by_key(|(index, _)| *index);
        answers.into_iter().map(|(_, answer)| answer).collect()
    }
}

/// The node's notifier when Web Push is set up: APNs (or nothing) for tokens, and a browser's push
/// service for subscriptions.
pub struct WithWebPush {
    pub tokens: Arc<dyn Notifier>,
    pub web: WebPush,
}

#[async_trait]
impl Notifier for WithWebPush {
    async fn send(&self, token: &PushToken, notice: &Notice) -> Result<(), PushError> {
        self.tokens.send(token, notice).await
    }

    async fn send_desk_changed(&self, token: &PushToken) -> Result<(), PushError> {
        self.tokens.send_desk_changed(token).await
    }

    fn web_push_key(&self) -> Option<VapidKey> {
        Some(self.web.key())
    }

    fn web_push_check_keys(&self, p256dh: &str, auth: &str) -> Result<(), String> {
        check_keys(p256dh, auth)
    }

    async fn send_web(
        &self,
        subscription: &WebSubscription,
        notice: &Notice,
    ) -> Result<(), PushError> {
        self.web.send(subscription, notice).await
    }

    async fn send_web_many(
        &self,
        subscriptions: &[WebSubscription],
        notice: &Notice,
    ) -> Vec<Result<(), PushError>> {
        self.web.send_many(subscriptions, notice).await
    }
}

#[cfg(test)]
mod tests;
