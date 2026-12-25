//! A sign-in token signed by a key the node has not loaded (agency#1300): the keys are fetched again once, for all
//! the requests that wait on it, at most once a minute; a key that appears then is taken; one that stays unknown
//! asks the browser to sign in again, and the log names it once for each key set fetched. A fetch that failed is
//! tried again a few seconds after it failed, not a minute, and its requests are told the keys cannot be read, not
//! that the key is unknown.
mod common;

use agency_adapters::access::CertSource;
use agency_adapters::client_api::SIGN_IN_AGAIN;
use agency_proto::clock::Duration;
use async_trait::async_trait;
use common::access::{
    access_token, access_token_with_header, behind_access_with_certs, PUBLIC_HOST, TEST_KEY_N,
};
use common::Running;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Answers the fetches in order, the last answer for every fetch after, after `delay`; counts them.
struct Certs {
    answers: Mutex<Vec<Result<Value, String>>>,
    fetches: AtomicUsize,
    delay: std::time::Duration,
}

impl Certs {
    fn new(answers: Vec<Result<Value, String>>) -> Arc<Self> {
        Self::slow(answers, std::time::Duration::ZERO)
    }

    fn slow(answers: Vec<Result<Value, String>>, delay: std::time::Duration) -> Arc<Self> {
        Arc::new(Self {
            answers: Mutex::new(answers),
            fetches: AtomicUsize::new(0),
            delay,
        })
    }

    fn fetches(&self) -> usize {
        self.fetches.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl CertSource for Certs {
    async fn certs(&self, _url: &str) -> Result<Value, String> {
        self.fetches.fetch_add(1, Ordering::SeqCst);
        tokio::time::sleep(self.delay).await;
        let mut answers = self.answers.lock().unwrap();
        if answers.len() > 1 {
            answers.remove(0)
        } else {
            answers[0].clone()
        }
    }
}

/// A key set with the test key under each of `ids`.
fn published(ids: &[&str]) -> Result<Value, String> {
    let keys: Vec<Value> = ids
        .iter()
        .map(|id| json!({ "kid": id, "kty": "RSA", "alg": "RS256", "n": TEST_KEY_N, "e": "AQAB" }))
        .collect();
    Ok(json!({ "keys": keys }))
}

/// The owner's `/api/me` through Access with a token signed by key id `k1`.
async fn owner_me(running: &Running) -> reqwest::Response {
    me_with(running, access_token("alice@example.com", |_| {})).await
}

/// `/api/me` through Access with `token` as the sign-in.
async fn me_with(running: &Running, token: String) -> reqwest::Response {
    reqwest::Client::new()
        .get(format!("{}/api/me", running.url()))
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1")
        .header("cf-access-jwt-assertion", token)
        .send()
        .await
        .unwrap()
}

/// The owner's token signed by key id `kid`.
fn token_of_key(kid: &str) -> String {
    access_token_with_header(
        "alice@example.com",
        |_| {},
        |header| {
            header.kid = Some(kid.into());
        },
    )
}

async fn status(running: &Running) -> u16 {
    owner_me(running).await.status().as_u16()
}

fn log_lines(running: &Running, containing: &str) -> usize {
    let text =
        std::fs::read_to_string(running.data_dir().join("logs/node.jsonl")).unwrap_or_default();
    text.lines()
        .filter(|line| line.contains(containing))
        .count()
}

#[tokio::test]
async fn a_key_published_after_the_node_fetched_is_taken_at_the_next_fetch_a_minute_on() {
    let certs = Certs::new(vec![published(&["k0"]), published(&["k0", "k1"])]);
    let running = behind_access_with_certs(certs.clone()).await;

    assert_eq!(status(&running).await, 401, "k1 is not in the keys fetched");
    assert_eq!(certs.fetches(), 1);
    assert_eq!(status(&running).await, 401, "no fetch within the minute");
    assert_eq!(certs.fetches(), 1, "at most one fetch a minute");

    running.clock.advance(Duration::seconds(61));
    assert_eq!(status(&running).await, 200, "the next fetch has k1");
    assert_eq!(certs.fetches(), 2);
    assert_eq!(status(&running).await, 200);
    assert_eq!(certs.fetches(), 2, "a known key fetches nothing");
}

#[tokio::test]
async fn a_key_that_stays_unknown_asks_the_browser_to_sign_in_again_and_is_logged_once() {
    let certs = Certs::new(vec![published(&["k0"])]);
    let running = behind_access_with_certs(certs.clone()).await;

    for _ in 0..3 {
        let response = owner_me(&running).await;
        assert_eq!(response.status(), 401);
        let cookies: Vec<String> = response
            .headers()
            .get_all("set-cookie")
            .iter()
            .map(|value| value.to_str().unwrap().to_owned())
            .collect();
        let body: Value = response.json().await.unwrap();
        assert_eq!(body["error"], SIGN_IN_AGAIN);
        assert_eq!(
            body["code"], "signInAgain",
            "the one 401 that asks for a sign-in"
        );
        assert_eq!(cookies.len(), 2, "{cookies:?}");
        assert!(
            cookies
                .iter()
                .all(|cookie| cookie.starts_with("CF_Authorization=;")
                    && cookie.contains("Max-Age=0"))
        );
        assert!(
            cookies.iter().any(|cookie| !cookie.contains("Domain=")),
            "the host-only cookie: {cookies:?}"
        );
        assert!(
            cookies
                .iter()
                .any(|cookie| cookie.contains(&format!("Domain={PUBLIC_HOST}"))),
            "{cookies:?}"
        );
    }
    assert_eq!(
        log_lines(&running, "unknown signing key k1"),
        1,
        "one line for the key id"
    );
    running.clock.advance(Duration::seconds(61));
    assert_eq!(status(&running).await, 401);
    assert_eq!(
        certs.fetches(),
        2,
        "fetched again a minute on, and k1 is still not there"
    );
    assert_eq!(
        log_lines(&running, "unknown signing key k1"),
        2,
        "named once more for the key set fetched since, and once only"
    );
    assert_eq!(status(&running).await, 401);
    assert_eq!(log_lines(&running, "unknown signing key k1"), 2);
}

#[tokio::test]
async fn requests_with_an_unknown_key_wait_for_the_one_fetch_and_are_all_let_in() {
    // A node just started has fetched nothing: the page's first requests come at once.
    let certs = Certs::slow(
        vec![published(&["k1"])],
        std::time::Duration::from_millis(300),
    );
    let running = behind_access_with_certs(certs.clone()).await;

    let requests = (0..8).map(|_| status(&running));
    let statuses = futures_util::future::join_all(requests).await;
    assert_eq!(
        statuses,
        vec![200; 8],
        "none is refused by the key set the fetch replaces"
    );
    assert_eq!(certs.fetches(), 1, "one fetch for all of them");
}

#[tokio::test]
async fn a_failed_fetch_is_tried_again_after_a_few_seconds_and_says_the_keys_cannot_be_read() {
    let certs = Certs::new(vec![Err("connection refused".into()), published(&["k1"])]);
    let running = behind_access_with_certs(certs.clone()).await;

    let response = owner_me(&running).await;
    assert_eq!(
        response.status(),
        503,
        "not an unknown key: nothing was read"
    );
    assert!(
        response.headers().get("set-cookie").is_none(),
        "the sign-in is not dropped"
    );
    assert_eq!(
        response.headers().get("retry-after").unwrap(),
        "5",
        "the seconds before the node tries again"
    );
    assert_eq!(status(&running).await, 503);
    assert_eq!(certs.fetches(), 1, "not tried again at once");
    assert_eq!(log_lines(&running, "cannot fetch the Access certs"), 1);

    running.clock.advance(Duration::seconds(6));
    assert_eq!(
        status(&running).await,
        200,
        "tried again within seconds, not a minute"
    );
    assert_eq!(certs.fetches(), 2);
}

#[tokio::test]
async fn a_token_that_no_key_could_pass_is_refused_without_a_fetch() {
    let certs = Certs::new(vec![published(&["k0", "k1"])]);
    let running = behind_access_with_certs(certs.clone()).await;

    let no_key_id = access_token_with_header(
        "alice@example.com",
        |_| {},
        |header| {
            header.kid = None;
        },
    );
    let mut hs256 = jsonwebtoken::Header::new(jsonwebtoken::Algorithm::HS256);
    hs256.kid = Some("k9".into());
    let other_algorithm = jsonwebtoken::encode(
        &hs256,
        &json!({ "aud": [common::access::AUDIENCE], "exp": 1_795_522_200, "email": "alice@example.com" }),
        &jsonwebtoken::EncodingKey::from_secret(b"secret").unwrap(),
    )
    .unwrap();
    for (what, token) in [("no key id", no_key_id), ("not RS256", other_algorithm)] {
        let response = me_with(&running, token).await;
        assert_eq!(
            response.status(),
            401,
            "{what}: a sign-in to make again, not a refusal of who signed in"
        );
        assert!(
            response.headers().get("set-cookie").is_none(),
            "{what}: the sign-in is not dropped"
        );
        let body: Value = response.json().await.unwrap();
        assert_eq!(body["code"], "signInAgain", "{what}: {body}");
    }
    assert_eq!(certs.fetches(), 0, "no keys could make either pass");
}

#[tokio::test]
async fn a_key_id_that_is_not_one_a_provider_writes_is_not_in_the_log() {
    let certs = Certs::new(vec![published(&["k0"])]);
    let running = behind_access_with_certs(certs).await;
    let longest = "a".repeat(64);
    let too_long = "b".repeat(65);

    for kid in [&longest, "has space", "", &too_long, "<script>"] {
        assert_eq!(
            me_with(&running, token_of_key(kid)).await.status(),
            401,
            "{kid:?}"
        );
    }
    let log = std::fs::read_to_string(running.data_dir().join("logs/node.jsonl")).unwrap();
    assert_eq!(log_lines(&running, "unknown signing key"), 2, "{log}");
    assert_eq!(
        log_lines(&running, &format!("unknown signing key {longest},")),
        1,
        "64 characters are a key id"
    );
    assert_eq!(
        log_lines(&running, "unknown signing key (malformed),"),
        1,
        "the others are named alike, once"
    );
    assert!(!log.contains(&too_long) && !log.contains("has space") && !log.contains("script"));
}

#[tokio::test]
async fn the_log_names_at_most_32_unknown_key_ids() {
    let certs = Certs::new(vec![published(&["k0"])]);
    let running = behind_access_with_certs(certs).await;

    for number in 0..40 {
        assert_eq!(
            me_with(&running, token_of_key(&format!("u{number}")))
                .await
                .status(),
            401
        );
    }
    assert_eq!(log_lines(&running, "unknown signing key u"), 32);

    // A fetch that succeeds starts the list again: the ids sent before cannot keep a later one out of the log.
    running.clock.advance(Duration::seconds(61));
    assert_eq!(me_with(&running, token_of_key("late")).await.status(), 401);
    assert_eq!(log_lines(&running, "unknown signing key late,"), 1);
}

#[tokio::test]
async fn a_key_set_with_no_usable_key_is_a_failed_fetch_and_drops_no_sign_in() {
    let certs = Certs::new(vec![published(&[]), published(&["k1"])]);
    let running = behind_access_with_certs(certs.clone()).await;

    let response = owner_me(&running).await;
    assert_eq!(
        response.status(),
        503,
        "an empty set is no answer about the key"
    );
    assert!(
        response.headers().get("set-cookie").is_none(),
        "the sign-in is not dropped"
    );
    assert_eq!(log_lines(&running, "the key set has no RS256 key"), 1);

    running.clock.advance(Duration::seconds(6));
    assert_eq!(status(&running).await, 200, "tried again within seconds");
    assert_eq!(certs.fetches(), 2);
}

/// Fails each fetch after the clock has gone on by `taking`, as a fetch that waits out its timeout does; counts them.
struct Hanging {
    clock: Mutex<Option<agency_adapters::memory::ManualClock>>,
    fetches: AtomicUsize,
    taking: Duration,
}

#[async_trait]
impl CertSource for Hanging {
    async fn certs(&self, _url: &str) -> Result<Value, String> {
        self.fetches.fetch_add(1, Ordering::SeqCst);
        if let Some(clock) = self.clock.lock().unwrap().as_ref() {
            clock.advance(self.taking);
        }
        Err("timed out".into())
    }
}

#[tokio::test]
async fn a_fetch_that_waited_out_its_timeout_is_not_tried_again_at_once() {
    let certs = Arc::new(Hanging {
        clock: Mutex::new(None),
        fetches: AtomicUsize::new(0),
        taking: Duration::seconds(10),
    });
    let running = behind_access_with_certs(certs.clone()).await;
    *certs.clock.lock().unwrap() = Some(running.clock.clone());

    assert_eq!(status(&running).await, 503);
    assert_eq!(status(&running).await, 503, "the keys still cannot be read");
    assert_eq!(
        certs.fetches.load(Ordering::SeqCst),
        1,
        "the next try waits from when the fetch failed, not from when it began"
    );
}
