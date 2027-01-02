use super::*;
use crate::memory::ManualClock;
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes128Gcm, Nonce};
use agency_proto::{Id, Timestamp};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use hkdf::Hkdf;
use p256::ecdh::diffie_hellman;
use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{Signature, VerifyingKey};
use p256::elliptic_curve::sec1::ToSec1Point;
use p256::elliptic_curve::Generate;
use p256::{PublicKey, SecretKey};
use std::sync::Mutex;

const T0: &str = "2026-11-24T12:00:00Z";

/// A browser: its subscription keys, and what decrypts a message to it.
struct Browser {
    secret: SecretKey,
    auth: [u8; 16],
}

impl Browser {
    fn new() -> Self {
        Self {
            secret: SecretKey::generate(),
            auth: [3u8; 16],
        }
    }

    fn public(&self) -> Vec<u8> {
        self.secret.public_key().to_sec1_bytes().to_vec()
    }

    fn subscription(&self, endpoint: &str) -> WebSubscription {
        WebSubscription {
            id: "abc".into(),
            endpoint: endpoint.into(),
            p256dh: B64.encode(self.public()),
            auth: B64.encode(self.auth),
            label: "Firefox".into(),
            registered_at: Timestamp::parse(T0).unwrap(),
            events: vec![agency_proto::client::PushEvent::Request],
            key_id: "k".into(),
            last_succeeded_at: None,
            last_failure: None,
            device: None,
            guest: None,
        }
    }

    /// RFC 8291, section 3.4, from the receiving side.
    fn decrypt(&self, body: &[u8]) -> Vec<u8> {
        let salt = &body[..16];
        let key_length = usize::from(body[20]);
        let as_public = &body[21..21 + key_length];
        let record = &body[21 + key_length..];
        let sender = PublicKey::from_sec1_bytes(as_public).unwrap();
        let shared = diffie_hellman(self.secret.to_nonzero_scalar(), sender.as_affine());
        let mut key_info = b"WebPush: info\0".to_vec();
        key_info.extend_from_slice(&self.public());
        key_info.extend_from_slice(as_public);
        let mut ikm = [0u8; 32];
        Hkdf::<Sha256>::new(Some(&self.auth), shared.raw_secret_bytes())
            .expand(&key_info, &mut ikm)
            .unwrap();
        let keys = Hkdf::<Sha256>::new(Some(salt), &ikm);
        let (mut cek, mut nonce) = ([0u8; 16], [0u8; 12]);
        keys.expand(b"Content-Encoding: aes128gcm\0", &mut cek)
            .unwrap();
        keys.expand(b"Content-Encoding: nonce\0", &mut nonce)
            .unwrap();
        let mut plain = Aes128Gcm::new((&cek).into())
            .decrypt(&Nonce::from(nonce), record)
            .unwrap();
        // RFC 8188, section 2: the padding is the zeros after the delimiter of the last record.
        while plain.last() == Some(&0) {
            plain.pop();
        }
        assert_eq!(plain.pop(), Some(0x02), "the delimiter of the last record");
        plain
    }
}

fn request_notice() -> Notice {
    Notice {
        kind: NoticeKind::Request {
            org: Id::parse("acme").unwrap(),
            team: Id::parse("app").unwrap(),
            request: "r-1".into(),
            team_label: Some("App team".into()),
            title: Some("Ship the release?".into()),
        },
        badge: 3,
    }
}

type Seen = Arc<Mutex<Vec<(String, HeaderMap, Vec<u8>)>>>;

/// A stand-in push service: answers with the status in the path (`/status/410`) and records each request.
async fn stand_in() -> (String, Seen) {
    let seen: Seen = Arc::default();
    let handler = |State(seen): State<Seen>,
                   axum::extract::Path(code): axum::extract::Path<u16>,
                   headers: HeaderMap,
                   body: axum::body::Bytes| async move {
        seen.lock()
            .unwrap()
            .push((format!("/status/{code}"), headers, body.to_vec()));
        if code == 307 {
            return (
                StatusCode::TEMPORARY_REDIRECT,
                [("location", "/status/201")],
            )
                .into_response();
        }
        StatusCode::from_u16(code).unwrap().into_response()
    };
    let other = |State(seen): State<Seen>, headers: HeaderMap| async move {
        seen.lock()
            .unwrap()
            .push(("/other".into(), headers, vec![]));
        StatusCode::OK
    };
    let app = axum::Router::new()
        .route("/status/{code}", axum::routing::post(handler))
        .route("/other", axum::routing::post(other))
        .with_state(seen.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (url, seen)
}

use axum::response::IntoResponse;

fn web_push() -> WebPush {
    WebPush::for_tests(Arc::new(ManualClock::at(T0)))
}

/// The first 16 octets of an aes128gcm body are the salt (RFC 8188).
#[tokio::test]
async fn each_message_has_a_fresh_salt_and_sender_key() {
    let (url, seen) = stand_in().await;
    let browser = Browser::new();
    let sender = web_push();
    let subscription = browser.subscription(&format!("{url}/status/201"));
    for _ in 0..2 {
        sender.send(&subscription, &request_notice()).await.unwrap();
    }
    let bodies: Vec<Vec<u8>> = seen
        .lock()
        .unwrap()
        .iter()
        .map(|one| one.2.clone())
        .collect();
    assert_ne!(bodies[0][..16], bodies[1][..16], "the salts differ");
    assert_ne!(bodies[0][..16], [0u8; 16], "a salt is not all zeros");
    assert_ne!(
        bodies[0][21..],
        bodies[1][21..],
        "the sender key and the ciphertext differ"
    );
}

#[tokio::test]
async fn a_message_reaches_the_browser_encrypted_and_signed() {
    let (url, seen) = stand_in().await;
    let browser = Browser::new();
    let sender = web_push();
    sender
        .send(
            &browser.subscription(&format!("{url}/status/201")),
            &request_notice(),
        )
        .await
        .unwrap();

    let (_, headers, body) = seen.lock().unwrap()[0].clone();
    let message: Value = serde_json::from_slice(&browser.decrypt(&body)).unwrap();
    assert_eq!(
        message,
        json!({
            "agency": { "org": "acme", "team": "app", "request": "r-1" },
            "label": "App team", "detail": "Ship the release?", "badge": 3
        })
    );
    let header = |name: &str| headers.get(name).unwrap().to_str().unwrap().to_owned();
    assert_eq!(header("content-encoding"), "aes128gcm");
    assert_eq!(header("ttl"), "3600");
    assert_eq!(header("urgency"), "high");
    assert!(header("topic").len() <= 32 && !header("topic").contains("r-1"));
    let authorization = header("authorization");
    let (jwt, key) = authorization
        .strip_prefix("vapid t=")
        .and_then(|rest| rest.split_once(", k="))
        .unwrap();
    assert_eq!(key, sender.key().public_key);
    let (signed, signature) = jwt.rsplit_once('.').unwrap();
    let verifying = VerifyingKey::from_sec1_bytes(&B64.decode(key).unwrap()).unwrap();
    let signature = Signature::from_slice(&B64.decode(signature).unwrap()).unwrap();
    assert!(verifying.verify(signed.as_bytes(), &signature).is_ok());
    let claims: Value =
        serde_json::from_slice(&B64.decode(signed.split('.').nth(1).unwrap()).unwrap()).unwrap();
    assert_eq!(claims["aud"], url, "the push service's origin");
    assert_eq!(claims["sub"], "mailto:ops@acme.example");
    assert_eq!(
        claims["exp"],
        ManualClock::at(T0).now().unix_timestamp() + 12 * 3600,
        "twelve hours from now"
    );
}

#[tokio::test]
async fn the_answers_of_a_push_service_map_to_sent_gone_and_failed() {
    let (url, _) = stand_in().await;
    let browser = Browser::new();
    let sender = web_push();
    let answer = |code: u16| {
        let subscription = browser.subscription(&format!("{url}/status/{code}"));
        let sender = &sender;
        async move { sender.send(&subscription, &request_notice()).await }
    };
    assert_eq!(answer(201).await, Ok(()));
    assert_eq!(answer(404).await, Err(PushError::Gone));
    assert_eq!(answer(410).await, Err(PushError::Gone));
    for code in [400, 401, 403, 413, 429, 500, 503] {
        let Err(PushError::Failed(why)) = answer(code).await else {
            panic!("{code} fails and is tried again");
        };
        assert!(
            why.contains(&code.to_string()) && !why.contains("status/"),
            "{why}"
        );
    }
}

#[tokio::test]
async fn a_redirect_is_not_followed() {
    let (url, seen) = stand_in().await;
    let result = web_push()
        .send(
            &Browser::new().subscription(&format!("{url}/status/307")),
            &request_notice(),
        )
        .await;
    assert!(matches!(result, Err(PushError::Failed(_))), "{result:?}");
    assert_eq!(
        seen.lock().unwrap().len(),
        1,
        "only the first address was asked"
    );
}

#[tokio::test]
async fn a_subscription_whose_keys_are_not_a_browsers_is_gone_without_a_request() {
    let (url, seen) = stand_in().await;
    let endpoint = format!("{url}/status/201");
    let browser = Browser::new();
    let mut not_base64 = browser.subscription(&endpoint);
    not_base64.auth = "***".into();
    let mut short_auth = browser.subscription(&endpoint);
    short_auth.auth = B64.encode([1u8; 8]);
    let mut not_a_point = browser.subscription(&endpoint);
    not_a_point.p256dh = B64.encode([4u8; 65]);
    for subscription in [not_base64, short_auth, not_a_point] {
        assert_eq!(
            web_push().send(&subscription, &request_notice()).await,
            Err(PushError::Gone)
        );
    }
    assert!(seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn the_node_sends_only_to_an_allowed_https_push_service() {
    let dir = tempfile::tempdir().unwrap();
    let sender = WebPush::new(
        &WebPushConfig {
            subject: None,
            extra_hosts: vec!["push.acme.example".into()],
        },
        "https://node.acme.example".into(),
        &dir.path().join("vapid.key"),
        Arc::new(ManualClock::at(T0)),
    )
    .unwrap();
    assert_eq!(sender.key().key_id.len(), 12);
    let browser = Browser::new();
    for endpoint in [
        "http://fcm.googleapis.com/fcm/send/x",
        "https://evil.example/fcm/send/x",
        "https://127.0.0.1/x",
        "https://localhost/x",
        "https://fcm.googleapis.com@evil.example/x",
        "https://[::1]/x",
        "https://fcm.googleapis.com:8443/x",
    ] {
        assert_eq!(
            sender
                .send(&browser.subscription(endpoint), &request_notice())
                .await,
            Err(PushError::Gone),
            "{endpoint}"
        );
    }
    // An allowed name that resolves inside the machine is refused when connecting, not sent to.
    let result = sender
        .send(
            &browser.subscription("https://push.acme.example/x"),
            &request_notice(),
        )
        .await;
    assert!(
        matches!(result, Err(PushError::Failed(_)) | Err(PushError::Gone)),
        "{result:?}"
    );
}

#[test]
fn what_the_worker_is_told_leaves_out_the_text_the_node_does_not_have() {
    let hidden = Notice {
        kind: NoticeKind::Request {
            org: Id::parse("acme").unwrap(),
            team: Id::parse("app").unwrap(),
            request: "r-1".into(),
            team_label: None,
            title: None,
        },
        badge: 1,
    };
    assert_eq!(
        payload(&hidden),
        json!({ "agency": { "org": "acme", "team": "app", "request": "r-1" }, "badge": 1 })
    );
    let device = |label: Option<&str>| Notice {
        kind: NoticeKind::Device {
            device: Id::parse("d-abcdef123456").unwrap(),
            label: label.map(str::to_owned),
        },
        badge: 0,
    };
    assert_eq!(
        payload(&device(Some("Pixel"))),
        json!({ "agency": { "type": "device" }, "badge": 0, "detail": "Pixel" })
    );
    assert_eq!(
        payload(&device(None)),
        json!({ "agency": { "type": "device" }, "badge": 0 })
    );
    let decision = Notice {
        kind: NoticeKind::Decision {
            org: Id::parse("acme").unwrap(),
            team: Id::parse("app").unwrap(),
            id: "dec-1".into(),
            title: Some("x".repeat(500)),
            is_outcome_unknown: false,
        },
        badge: 0,
    };
    let message = payload(&decision);
    assert_eq!(
        message["agency"],
        json!({ "type": "decision", "org": "acme", "team": "app", "id": "dec-1" })
    );
    let mut unknown = decision.clone();
    if let NoticeKind::Decision {
        is_outcome_unknown, ..
    } = &mut unknown.kind
    {
        *is_outcome_unknown = true;
    }
    assert_eq!(
        payload(&unknown)["agency"],
        json!({ "type": "decision", "org": "acme", "team": "app", "id": "dec-1", "code": "envelopeCutShort" })
    );
    assert_eq!(
        message["detail"].as_str().unwrap().chars().count(),
        TEXT_CHARS,
        "a long title is cut"
    );
    assert_eq!(urgency(&device(None)), "normal");
}

#[tokio::test]
async fn the_client_of_a_real_node_does_not_connect_to_a_name_that_resolves_inside_the_machine() {
    let (url, seen) = stand_in().await;
    let port = url.rsplit(':').next().unwrap();
    let address = format!("http://localhost:{port}/other");
    // Without the filter, the stand-in is reached through the name: the check below is not vacuous.
    assert!(web_push().http.post(&address).send().await.is_ok());
    assert_eq!(seen.lock().unwrap().len(), 1);

    let dir = tempfile::tempdir().unwrap();
    let node_sender = WebPush::new(
        &WebPushConfig::default(),
        "https://node.acme.example".into(),
        &dir.path().join("vapid.key"),
        Arc::new(ManualClock::at(T0)),
    )
    .unwrap();
    assert!(node_sender.http.post(&address).send().await.is_err());
    assert_eq!(
        seen.lock().unwrap().len(),
        1,
        "the stand-in saw nothing more"
    );

    // `http` is refused by the client itself, even to an address, which no name resolution would stop.
    let by_address = format!("http://127.0.0.1:{port}/other");
    assert!(web_push().http.post(&by_address).send().await.is_ok());
    assert_eq!(
        seen.lock().unwrap().len(),
        2,
        "the stand-in takes it by address"
    );
    assert!(node_sender.http.post(&by_address).send().await.is_err());
    assert_eq!(
        seen.lock().unwrap().len(),
        2,
        "the node's client does not speak plain http"
    );
}

/// A listener that counts the connections made to it, and answers none.
async fn counting() -> (String, Arc<std::sync::atomic::AtomicUsize>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let connections = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = Arc::clone(&connections);
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            drop(stream);
        }
    });
    (url, connections)
}

#[tokio::test]
async fn the_client_connects_through_no_proxy_it_is_given() {
    let (url, seen) = stand_in().await;
    let (proxy, through_proxy) = counting().await;
    // A builder that names a proxy, as the environment of the node's process may: the client does not use it.
    let builder = reqwest::Client::builder().proxy(reqwest::Proxy::all(&proxy).unwrap());
    let http = client(builder, true).unwrap();

    assert!(http.post(format!("{url}/other")).send().await.is_ok());

    assert_eq!(seen.lock().unwrap().len(), 1, "the stand-in was reached");
    assert_eq!(
        through_proxy.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "the proxy was used"
    );
}

/// A body is cut to the octets a message holds, at a character.
#[test]
fn a_long_body_is_cut_at_a_character() {
    assert_eq!(cut_octets("abc", 900), "abc");
    assert_eq!(cut_octets("\u{3042}\u{3044}", 6), "\u{3042}\u{3044}");
    assert_eq!(cut_octets("\u{3042}\u{3044}", 5), "\u{3042}");
    assert_eq!(cut_octets("\u{3042}\u{3044}", 2), "");
}

#[test]
fn keys_are_checked_to_be_a_browsers() {
    let browser = Browser::new();
    let (public, auth) = (B64.encode(browser.public()), B64.encode(browser.auth));
    assert!(check_keys(&public, &auth).is_ok());
    let off_curve = B64.encode([4u8; 65]);
    // The same key as a compressed point (33 octets, 0x02 or 0x03 first) is on the curve and still refused.
    let compressed = B64.encode(browser.secret.public_key().to_sec1_point(true).as_bytes());
    let short_auth = B64.encode([1u8; 15]);
    for (p256dh, secret) in [
        (off_curve.as_str(), auth.as_str()),
        (compressed.as_str(), auth.as_str()),
        (public.as_str(), short_auth.as_str()),
        (public.as_str(), "***"),
        ("***", auth.as_str()),
        ("", auth.as_str()),
    ] {
        assert!(check_keys(p256dh, secret).is_err(), "{p256dh} {secret}");
    }
}

#[test]
fn a_reference_a_runtime_chose_travels_only_when_it_is_a_plain_identifier() {
    let request = |reference: &str| Notice {
        kind: NoticeKind::Request {
            org: Id::parse("acme").unwrap(),
            team: Id::parse("app").unwrap(),
            request: reference.into(),
            team_label: None,
            title: None,
        },
        badge: 1,
    };
    let decision = |reference: &str| Notice {
        kind: NoticeKind::Decision {
            org: Id::parse("acme").unwrap(),
            team: Id::parse("app").unwrap(),
            id: reference.into(),
            title: None,
            is_outcome_unknown: false,
        },
        badge: 0,
    };
    for plain in [
        "r-1",
        "app#10".replace('#', "_").as_str(),
        "A.b_c-9",
        &"x".repeat(200),
    ] {
        assert_eq!(
            payload(&request(plain))["agency"]["request"],
            plain,
            "{plain}"
        );
        assert_eq!(payload(&decision(plain))["agency"]["id"], plain, "{plain}");
    }
    for other in [
        "a/b",
        "a b",
        "app#10",
        "a:b",
        "../x",
        ".",
        "..",
        "",
        "é",
        "a\nb",
        &"x".repeat(201),
    ] {
        let message = payload(&request(other));
        assert!(
            message["agency"].get("request").is_none(),
            "{other:?}: {message}"
        );
        assert_eq!(
            message["agency"]["org"], "acme",
            "the rest of what the notice is about stays"
        );
        let refused = payload(&decision(other));
        assert!(
            refused["agency"].get("id").is_none(),
            "{other:?}: {refused}"
        );
        assert_eq!(refused["agency"]["type"], "decision");
    }
}

/// A stand-in push service that holds every request at a gate until the test opens it, then answers after a while, and
/// counts the requests it holds.
struct GatedStandIn {
    url: String,
    inside: Arc<std::sync::atomic::AtomicUsize>,
    most: Arc<std::sync::atomic::AtomicUsize>,
    gate: tokio::sync::watch::Sender<bool>,
}

impl GatedStandIn {
    async fn new() -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let (inside, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (gate, opened) = tokio::sync::watch::channel(false);
        let (held, highest) = (inside.clone(), most.clone());
        let handler =
            move |axum::extract::Path((code, millis)): axum::extract::Path<(u16, u64)>| {
                let (held, highest, mut opened) = (held.clone(), highest.clone(), opened.clone());
                async move {
                    let now = held.fetch_add(1, Ordering::SeqCst) + 1;
                    highest.fetch_max(now, Ordering::SeqCst);
                    opened.wait_for(|is_open| *is_open).await.unwrap();
                    tokio::time::sleep(std::time::Duration::from_millis(millis)).await;
                    held.fetch_sub(1, Ordering::SeqCst);
                    StatusCode::from_u16(code).unwrap().into_response()
                }
            };
        let app =
            axum::Router::new().route("/status/{code}/{millis}", axum::routing::post(handler));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self {
            url,
            inside,
            most,
            gate,
        }
    }

    fn inside(&self) -> usize {
        self.inside.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn most(&self) -> usize {
        self.most.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Waits until `count` requests are held, for at most 20 seconds.
    async fn until_held(&self, count: usize) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while self.inside() < count {
            assert!(
                std::time::Instant::now() < deadline,
                "{} held, not {count}",
                self.inside()
            );
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }
}

#[tokio::test]
async fn several_subscriptions_are_sent_to_a_few_at_once_and_answered_in_their_own_order() {
    let stand_in = GatedStandIn::new().await;
    let browser = Browser::new();
    // Even ones are taken, odd ones are gone, and the earlier a subscription the longer its push service takes, so that the
    // answers finish in the opposite order: they must still come back in the order of the subscriptions.
    let subscriptions: Vec<WebSubscription> = (0..12u64)
        .map(|n| {
            browser.subscription(&format!(
                "{}/status/{}/{}",
                stand_in.url,
                if n % 2 == 0 { 201 } else { 410 },
                300 - n * 20
            ))
        })
        .collect();
    let sending = tokio::spawn(async move {
        web_push()
            .send_many(&subscriptions, &request_notice())
            .await
    });
    // The gate holds every request, so how many are sent at once does not depend on how fast the machine is: AT_ONCE are
    // held, and no other is sent while they are.
    stand_in.until_held(AT_ONCE).await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(
        stand_in.inside(),
        AT_ONCE,
        "no more are sent while AT_ONCE are held"
    );
    stand_in.gate.send(true).unwrap();
    let answers = sending.await.unwrap();
    let expected: Vec<Result<(), PushError>> = (0..12)
        .map(|n| {
            if n % 2 == 0 {
                Ok(())
            } else {
                Err(PushError::Gone)
            }
        })
        .collect();
    assert_eq!(answers, expected);
    assert_eq!(
        stand_in.most(),
        AT_ONCE,
        "no more than AT_ONCE are held at once"
    );
    assert!(web_push()
        .send_many(&[], &request_notice())
        .await
        .is_empty());
}

#[tokio::test]
async fn a_failure_names_the_service_and_the_status_and_never_what_the_service_said() {
    let app = axum::Router::new().route(
        "/status",
        axum::routing::post(|| async {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "the body says: secret detail about the browser",
            )
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let answer = web_push()
        .send(
            &Browser::new().subscription(&format!("{url}/status")),
            &request_notice(),
        )
        .await;
    assert_eq!(
        answer,
        Err(PushError::Failed(format!("{url} answered 503")))
    );
}

#[tokio::test]
async fn an_unreachable_push_service_is_said_so_by_its_origin_without_the_path_that_names_the_browser(
) {
    let endpoint = "http://127.0.0.1:1/fcm/send/the-browsers-own-secret-path";
    let Err(PushError::Failed(why)) = web_push()
        .send(&Browser::new().subscription(endpoint), &request_notice())
        .await
    else {
        panic!("a closed port answers nothing");
    };
    assert_eq!(why, "http://127.0.0.1:1 is unreachable");
    assert!(!why.contains("secret") && !why.contains("/fcm"), "{why}");
}

mod lengths;

mod topics;
