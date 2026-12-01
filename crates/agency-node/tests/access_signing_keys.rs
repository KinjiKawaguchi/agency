//! A sign-in token signed by a key the node has not loaded (agency#1300): the keys are fetched again once, for all
//! the requests that wait on it, at most once a minute; a key that appears then is taken; one that stays unknown
//! asks the browser to sign in again, and the log names it once. A fetch that failed is tried again after a few
//! seconds, not a minute, and its requests are told the keys cannot be read, not that the key is unknown.
mod common;

use agency_adapters::access::CertSource;
use agency_adapters::client_api::SIGN_IN_AGAIN;
use agency_proto::clock::Duration;
use async_trait::async_trait;
use common::access::{access_token, behind_access_with_certs, PUBLIC_HOST, TEST_KEY_N};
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
    reqwest::Client::new()
        .get(format!("{}/api/me", running.url()))
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1")
        .header(
            "cf-access-jwt-assertion",
            access_token("alice@example.com", |_| {}),
        )
        .send()
        .await
        .unwrap()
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
    running.clock.advance(Duration::seconds(61));
    assert_eq!(status(&running).await, 401);
    assert_eq!(
        certs.fetches(),
        2,
        "fetched again a minute on, and k1 is still not there"
    );
    assert_eq!(
        log_lines(&running, "unknown signing key k1"),
        1,
        "one line for the key id"
    );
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
