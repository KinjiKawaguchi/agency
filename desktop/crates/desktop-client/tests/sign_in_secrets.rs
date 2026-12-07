//! What a sign-in keeps to itself: the verifier and the token leave the app only in the redeem's body and in
//! `cf-access-token`, whatever they are, and the redeem is exactly what the protocol asks.
mod support;

use desktop_client::{
    ClientIdentity, NodeOrigin,
    signin::{Cancel, SignInSettings, challenge_of, sign_in},
};
use proptest::prelude::*;
use std::{sync::Arc, time::Duration};
use support::{
    flow::{FakeBrowser, MemoryStore, Node, TOKEN},
    server::{Server, response},
};
use url::Url;

fn run(node: &Node) -> (String, Vec<String>, Vec<String>, String) {
    let server = node.start();
    let origin = NodeOrigin::new(&server.address).unwrap();
    let identity = ClientIdentity::current("0.1.0", Some(7)).unwrap();
    let settings = SignInSettings {
        identity: &identity,
        wait: Duration::from_secs(10),
        page: "Done.",
        cancel: &Cancel::default(),
    };
    let (browser, store) = (FakeBrowser::new(true), MemoryStore::default());
    let result = sign_in(&origin, &settings, &browser, &store, &|_| ());
    let shown = format!("{result:?}");
    let opened = browser.opened.lock().unwrap().clone();
    (
        shown,
        opened,
        server.finish(),
        format!("{:?}", store.calls.lock().unwrap()),
    )
}

fn redeem_of(requests: &[String]) -> &String {
    requests
        .iter()
        .find(|r| r.starts_with("POST /app/redeem"))
        .unwrap()
}

fn verifier_of(request: &str) -> String {
    let body: serde_json::Value =
        serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    body["verifier"].as_str().unwrap().to_owned()
}

#[test]
fn the_redeem_is_exactly_the_code_and_the_verifier_the_handoffs_challenge_was_made_from() {
    let (_, opened, requests, _) = run(&Node::signing_in(TOKEN));
    let redeem = redeem_of(&requests);
    let (head, body) = redeem.split_once("\r\n\r\n").unwrap();
    let object: serde_json::Map<String, serde_json::Value> = serde_json::from_str(body).unwrap();
    let mut names: Vec<_> = object.keys().map(String::as_str).collect();
    names.sort();
    assert_eq!(names, ["code", "verifier"], "exactly those two members");
    assert_eq!(object["code"], support::flow::CODE);
    assert!(
        head.to_ascii_lowercase()
            .contains("content-type: application/json")
    );
    assert!(
        !head.to_ascii_lowercase().contains("cf-access-token"),
        "no sign-in goes with the sign-in"
    );
    let challenge = Url::parse(&opened[0])
        .unwrap()
        .query_pairs()
        .find(|(k, _)| k == "challenge")
        .unwrap()
        .1
        .into_owned();
    assert_eq!(
        challenge_of(object["verifier"].as_str().unwrap()),
        challenge
    );
}

#[test]
fn no_redirect_of_the_redeem_is_followed_so_no_second_origin_sees_the_code_or_the_verifier() {
    for status in [301, 302, 303, 307, 308] {
        let other = Server::start(|_| response(200, b"{}"));
        let destination = other.address.clone();
        let mut node = Node::signing_in(TOKEN);
        node.redeem = Arc::new(move || {
            format!("HTTP/1.1 {status} Moved\r\nLocation: {destination}/app/redeem\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").into_bytes()
        });
        let (shown, _, _, _) = run(&node);
        assert!(shown.contains("Redirected"), "{status}: {shown}");
        assert!(
            other.finish().is_empty(),
            "{status} reached a second origin"
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]
    /// Whatever the token, it is in no URL the browser opens, in no request but its own header, and in no text
    /// the sign-in shows; the verifier is in no URL and in no request but the redeem's body.
    #[test]
    fn the_token_and_the_verifier_leave_the_app_only_where_the_protocol_puts_them(token in "[A-Za-z0-9._-]{20,300}") {
        let (shown, opened, requests, calls) = run(&Node::signing_in(&token));
        let verifier = verifier_of(redeem_of(&requests));
        for text in opened.iter().chain([&shown, &calls]) {
            prop_assert!(!text.contains(&token) && !text.contains(&verifier), "{text}");
        }
        for request in &requests {
            let line = request.lines().next().unwrap();
            prop_assert!(!line.contains(&token) && !line.contains(&verifier), "{line}");
            if request.starts_with("POST /app/redeem") {
                prop_assert!(!request.contains(&token));
            } else {
                prop_assert!(!request.contains(&verifier), "{request}");
            }
        }
        let with_token = requests.iter().filter(|r| r.contains(&token)).count();
        prop_assert_eq!(with_token, 1, "only the one read for the account carries it");
    }
}
