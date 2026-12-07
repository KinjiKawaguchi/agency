//! One sign-in against a fake node: the store first, the handoff, the browser, the redeem, the account, the store.
mod support;

use desktop_client::{
    ClientIdentity, NodeOrigin,
    signin::{Cancel, SignInError, SignInSettings, StoreError, TokenKey, TokenStore, sign_in},
};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use support::{
    flow::{FakeBrowser, LOOPBACK_OFF, MemoryStore, Node, TOKEN},
    server::response,
};

fn identity() -> ClientIdentity {
    ClientIdentity::current("0.1.0", Some(7)).unwrap()
}

fn run(
    node: &Node,
    browser: &FakeBrowser,
    store: &MemoryStore,
    wait: Duration,
) -> (Result<TokenKey, SignInError>, Vec<String>, Vec<u16>) {
    let server = node.start();
    let origin = NodeOrigin::new(&server.address).unwrap();
    let identity = identity();
    let settings = SignInSettings {
        identity: &identity,
        wait,
        page: "You can close this page.",
        cancel: &Cancel::default(),
    };
    let ports = Mutex::new(Vec::new());
    let result = sign_in(&origin, &settings, browser, store, &|port| {
        ports.lock().unwrap().push(port)
    });
    (result, server.finish(), ports.into_inner().unwrap())
}

#[test]
fn a_sign_in_keeps_the_token_for_the_node_and_the_account_it_read_and_tells_the_port_first() {
    let (node, browser, store) = (
        Node::signing_in(TOKEN),
        FakeBrowser::new(true),
        MemoryStore::default(),
    );
    let (result, requests, ports) = run(&node, &browser, &store, Duration::from_secs(10));
    let key = result.unwrap();
    assert_eq!(key.account(), "alice");
    assert!(key.origin().starts_with("http://127.0.0.1:"));
    assert_eq!(
        store.kept.lock().unwrap().get(&key).map(String::as_str),
        Some(TOKEN)
    );
    assert_eq!(
        ports.len(),
        1,
        "the port is told once, for the person to compare"
    );
    let opened = browser.opened.lock().unwrap();
    assert_eq!(opened.len(), 1);
    assert!(opened[0].contains(&format!("port={}", ports[0])));
    let me: Vec<_> = requests
        .iter()
        .filter(|r| r.starts_with("GET /api/me"))
        .collect();
    assert_eq!(me.len(), 1, "the token is read once, for the account");
    assert!(me[0].contains(&format!("\r\ncf-access-token: {TOKEN}\r\n")));
}

#[test]
fn the_store_is_asked_first_and_without_one_nothing_else_happens() {
    for error in [StoreError::Unavailable, StoreError::Failed] {
        let (node, browser) = (Node::signing_in(TOKEN), FakeBrowser::new(true));
        let store = MemoryStore::failing(error);
        let (result, requests, ports) = run(&node, &browser, &store, Duration::from_secs(5));
        assert_eq!(result.unwrap_err(), SignInError::NoSecretStore);
        assert!(requests.is_empty(), "no request to the node: {requests:?}");
        assert!(browser.opened.lock().unwrap().is_empty() && ports.is_empty());
        assert_eq!(*store.calls.lock().unwrap(), ["check"]);
    }
}

#[test]
fn a_store_that_cannot_keep_the_token_ends_the_sign_in_with_nothing_kept() {
    struct FullStore(MemoryStore);
    impl TokenStore for FullStore {
        fn account_of(
            &self,
            origin: &desktop_client::NodeOrigin,
        ) -> Result<Option<String>, StoreError> {
            self.0.account_of(origin)
        }
        fn check(&self) -> Result<(), StoreError> {
            Ok(())
        }
        fn load(&self, key: &TokenKey) -> Result<Option<desktop_client::Token>, StoreError> {
            self.0.load(key)
        }
        fn save(&self, _: &TokenKey, _: &desktop_client::Token) -> Result<(), StoreError> {
            Err(StoreError::Failed)
        }
        fn discard(&self, key: &TokenKey) -> Result<(), StoreError> {
            self.0.discard(key)
        }
    }
    let server = Node::signing_in(TOKEN).start();
    let origin = NodeOrigin::new(&server.address).unwrap();
    let identity = identity();
    let settings = SignInSettings {
        identity: &identity,
        wait: Duration::from_secs(10),
        page: "x",
        cancel: &Cancel::default(),
    };
    let store = FullStore(MemoryStore::default());
    let result = sign_in(&origin, &settings, &FakeBrowser::new(true), &store, &|_| ());
    assert_eq!(result.unwrap_err(), SignInError::NoSecretStore);
    assert!(
        store.0.kept.lock().unwrap().is_empty(),
        "no file, no other place"
    );
}

#[test]
fn a_node_that_has_the_loopback_off_is_told_before_the_browser_opens() {
    let mut node = Node::signing_in(TOKEN);
    node.handoff = Arc::new(|| response(400, LOOPBACK_OFF.as_bytes()));
    let (browser, store) = (FakeBrowser::new(true), MemoryStore::default());
    let (result, requests, ports) = run(&node, &browser, &store, Duration::from_secs(5));
    assert_eq!(result.unwrap_err(), SignInError::NotSetUp);
    assert!(browser.opened.lock().unwrap().is_empty() && ports.is_empty());
    assert!(
        requests
            .iter()
            .all(|r| !r.starts_with("POST /app/redeem") && !r.starts_with("GET /api/me"))
    );
    assert!(store.kept.lock().unwrap().is_empty());
}

#[test]
fn another_400_or_a_refusal_to_answer_is_left_to_the_browser() {
    for handoff in [
        response(400, b"the query must be state, challenge"),
        response(500, LOOPBACK_OFF.as_bytes()),
        response(200, LOOPBACK_OFF.as_bytes()),
        response(500, b"x"),
        response(200, b"page"),
    ] {
        let mut node = Node::signing_in(TOKEN);
        node.handoff = Arc::new(move || handoff.clone());
        let (browser, store) = (FakeBrowser::new(true), MemoryStore::default());
        let (result, _, _) = run(&node, &browser, &store, Duration::from_secs(10));
        assert!(result.is_ok());
        assert_eq!(browser.opened.lock().unwrap().len(), 1);
    }
}

#[test]
fn no_callback_in_time_ends_the_sign_in_and_keeps_nothing() {
    let (node, browser, store) = (
        Node::signing_in(TOKEN),
        FakeBrowser::new(false),
        MemoryStore::default(),
    );
    let (result, requests, _) = run(&node, &browser, &store, Duration::from_millis(300));
    assert_eq!(result.unwrap_err(), SignInError::TimedOut);
    assert!(requests.iter().all(|r| !r.starts_with("POST /app/redeem")));
    assert!(store.kept.lock().unwrap().is_empty());
}

#[test]
fn every_way_the_redeem_fails_is_told_by_kind_and_keeps_nothing() {
    let moved = b"HTTP/1.1 302 Found\r\nLocation: https://team.example/login\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec();
    let cases: Vec<(Vec<u8>, SignInError)> = vec![
        (response(400, b"{}"), SignInError::Refused),
        (response(404, b"{}"), SignInError::NotSetUp),
        (response(429, b"{}"), SignInError::TooManyTries),
        (
            response(500, b"{\"token\":\"abc\"}"),
            SignInError::BadAnswer,
        ),
        (moved, SignInError::Redirected),
        (
            response(200, b"{\"token\":\"has a space\"}"),
            SignInError::BadAnswer,
        ),
        (response(200, b"{\"token\":5}"), SignInError::BadAnswer),
        (response(200, b"{}"), SignInError::BadAnswer),
        (response(200, b"not json"), SignInError::BadAnswer),
    ];
    for (answer, expected) in cases {
        let mut node = Node::signing_in(TOKEN);
        node.redeem = Arc::new(move || answer.clone());
        let (browser, store) = (FakeBrowser::new(true), MemoryStore::default());
        let (result, _, _) = run(&node, &browser, &store, Duration::from_secs(10));
        assert_eq!(result.unwrap_err(), expected);
        assert!(store.kept.lock().unwrap().is_empty(), "{expected:?}");
    }
}

#[test]
fn an_answer_over_the_bound_is_refused() {
    // Valid but for its size: what the bound cuts off is only blanks, so a cut body would still read.
    let big = format!("{{\"token\":\"abc\"}}{}", " ".repeat(40 * 1024));
    let mut node = Node::signing_in(TOKEN);
    node.redeem = Arc::new(move || response(200, big.as_bytes()));
    let (browser, store) = (FakeBrowser::new(true), MemoryStore::default());
    let (result, _, _) = run(&node, &browser, &store, Duration::from_secs(10));
    assert_eq!(result.unwrap_err(), SignInError::BadAnswer);
    assert!(store.kept.lock().unwrap().is_empty());
}

#[test]
fn a_redirect_of_the_account_read_is_told_as_a_redirect() {
    let mut node = Node::signing_in(TOKEN);
    node.me_answer = Some(
        b"HTTP/1.1 302 Found\r\nLocation: https://team.example/login\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
    );
    let (browser, store) = (FakeBrowser::new(true), MemoryStore::default());
    let (result, _, _) = run(&node, &browser, &store, Duration::from_secs(10));
    assert_eq!(result.unwrap_err(), SignInError::Redirected);
    assert!(
        store.kept.lock().unwrap().is_empty(),
        "a token that cannot be read is not kept"
    );
}

#[test]
fn a_cancelled_sign_in_takes_no_callback_redeems_nothing_and_keeps_nothing() {
    let server = Node::signing_in(TOKEN).start();
    let origin = NodeOrigin::new(&server.address).unwrap();
    let identity = identity();
    let cancel = Cancel::default();
    let settings = SignInSettings {
        identity: &identity,
        wait: Duration::from_secs(10),
        page: "x",
        cancel: &cancel,
    };
    let (browser, store) = (FakeBrowser::new(true), MemoryStore::default());
    // The person cancels as soon as the port is told, and the browser comes back anyway.
    let result = sign_in(&origin, &settings, &browser, &store, &|_| cancel.cancel());
    assert_eq!(result.unwrap_err(), SignInError::Cancelled);
    assert!(store.kept.lock().unwrap().is_empty());
    assert_eq!(*store.calls.lock().unwrap(), ["check"]);
    let requests = server.finish();
    assert!(
        requests.iter().all(|request| !request.starts_with("POST ")),
        "no code is redeemed: {requests:?}"
    );
}
