//! The writes of talk over HTTP: the token and the identity go with them as with a read, the body is sent byte for
//! byte, and a redirect is never followed.
mod support;

use desktop_client::signin::{StoredTransport, TokenKey, TokenStore};
use desktop_client::talk::{MessageAnswer, ReadMarkAnswer, TalkWith};
use desktop_client::{
    ClientIdentity, DevelopmentTransport, Error, NodeOrigin, ReadClient, SignedInTransport, Token,
    WriteRoute, WriteTransport,
};
use std::sync::Arc;
use support::{
    ME,
    flow::{MemoryStore, TOKEN},
    server::{Server, response},
};

fn identity() -> ClientIdentity {
    ClientIdentity::current("0.1.0", Some(7)).unwrap()
}

fn signed_in(address: &str) -> SignedInTransport {
    SignedInTransport::new(
        NodeOrigin::new(address).unwrap(),
        Token::new(TOKEN).unwrap(),
    )
    .unwrap()
}

fn message_route() -> WriteRoute {
    WriteRoute::Message {
        org: "acme".into(),
        team: "app".into(),
    }
}

/// The body of a request as the server read it: what follows the blank line.
fn body_of(request: &str) -> &str {
    request.split_once("\r\n\r\n").unwrap().1
}

#[test]
fn a_post_carries_the_token_both_identity_headers_and_the_body_as_given() {
    let server = Server::start(|_| response(202, br#"{"outcome":"queued"}"#));
    let body = br#"{"message":{"body":{"text":"hi there"}}}"#;
    let answer = signed_in(&server.address)
        .post(&message_route(), body, &identity())
        .unwrap();
    assert_eq!(answer.status, 202);
    assert_eq!(answer.body, br#"{"outcome":"queued"}"#);
    let requests = server.finish();
    let [request] = requests.as_slice() else {
        panic!("one request");
    };
    assert!(request.starts_with("POST /api/orgs/acme/teams/app/messages HTTP/1.1"));
    let lower = request.to_ascii_lowercase();
    assert!(request.contains(&format!("\r\ncf-access-token: {TOKEN}\r\n")));
    assert!(lower.contains(&format!("\r\nx-agency-client: {}\r\n", identity().header())));
    assert!(lower.contains("\r\nx-agency-client-api: 1\r\n"));
    assert!(lower.contains("\r\ncontent-type: application/json\r\n"));
    assert_eq!(body_of(request).as_bytes(), body);
}

#[test]
fn the_wait_a_node_gives_is_read_from_its_header_as_written() {
    let server = Server::start(|_| {
        b"HTTP/1.1 503 Test\r\nRetry-After: 5\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}"
            .to_vec()
    });
    let answer = signed_in(&server.address)
        .post(&message_route(), b"{}", &identity())
        .unwrap();
    assert_eq!(
        (answer.status, answer.retry_after.as_deref()),
        (503, Some("5"))
    );
    server.finish();
}

#[test]
fn a_redirect_of_a_post_is_not_followed_so_no_second_origin_sees_the_token_or_the_message() {
    for status in [301, 302, 303, 307, 308] {
        let other = Server::start(|_| response(202, br#"{"outcome":"queued"}"#));
        let destination = other.address.clone();
        let first = Server::start(move |_| {
            format!(
                "HTTP/1.1 {status} Moved\r\nLocation: {destination}/api/orgs/acme/teams/app/messages\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
            .into_bytes()
        });
        let posted = signed_in(&first.address).post(&message_route(), b"{}", &identity());
        assert!(matches!(posted, Err(Error::Redirect)), "{status}");
        assert_eq!(first.finish().len(), 1, "{status}");
        assert!(
            other.finish().is_empty(),
            "{status} reached a second origin"
        );
    }
}

#[test]
fn an_answer_over_the_limit_is_refused_as_a_read_is() {
    let server = Server::start(|_| response(200, &vec![b' '; 4 * 1024 * 1024 + 1]));
    let posted = signed_in(&server.address).post(&message_route(), b"{}", &identity());
    assert!(matches!(posted, Err(Error::ResponseTooLarge)));
    server.finish();
}

#[test]
fn a_401_of_the_post_is_told_apart_by_a_read_of_the_same_token() {
    let server = Server::start(|request| {
        if request.starts_with("POST ") {
            response(
                401,
                br#"{"error":"not signed by one of the account's devices"}"#,
            )
        } else {
            response(200, ME.as_bytes())
        }
    });
    let client = ReadClient::new(signed_in(&server.address), identity());
    assert_eq!(
        client.post_message("acme", "app", b"{}"),
        Ok(MessageAnswer::DeviceNotAccepted)
    );
    let requests = server.finish();
    assert_eq!(requests.len(), 2);
    assert!(requests[1].starts_with("GET /api/me "));
    assert!(requests[1].contains(&format!("\r\ncf-access-token: {TOKEN}\r\n")));
}

#[test]
fn a_kept_token_writes_as_it_reads_and_only_to_its_own_node() {
    let server = Server::start(|request| {
        if request.contains("/read ") {
            response(200, br#"{"unread":0}"#)
        } else {
            response(202, br#"{"outcome":"queued"}"#)
        }
    });
    let origin = NodeOrigin::new(&server.address).unwrap();
    let store = Arc::new(MemoryStore::default());
    let key = TokenKey::new(&origin, "alice").unwrap();
    store.save(&key, &Token::new(TOKEN).unwrap()).unwrap();
    let transport = StoredTransport::open(&origin, store, key).unwrap().unwrap();
    let client = ReadClient::new(transport, identity());
    client.post_message("acme", "app", b"{}").unwrap();
    client
        .mark_read("acme", "app", &TalkWith::new("lead").unwrap(), "m-1")
        .unwrap();
    let requests = server.finish();
    assert!(requests[0].starts_with("POST /api/orgs/acme/teams/app/messages "));
    assert!(requests[1].starts_with("POST /api/orgs/acme/teams/app/conversations/lead/read "));
    for request in &requests {
        assert!(request.contains(&format!("\r\ncf-access-token: {TOKEN}\r\n")));
    }
    assert_eq!(body_of(&requests[1]), r#"{"through":"m-1"}"#);
}

#[test]
fn a_disposable_node_takes_a_post_without_any_token() {
    let server = Server::start(|_| response(409, br#"{"error":"over an hour old"}"#));
    let transport = DevelopmentTransport::new(&server.address).unwrap();
    let client = ReadClient::new(transport, identity());
    assert_eq!(
        client.post_message("acme", "app", b"{}"),
        Ok(MessageAnswer::Refused(Some("over an hour old".into())))
    );
    assert_eq!(
        client.mark_read("acme", "app", &TalkWith::new("lead").unwrap(), "m-1"),
        Ok(ReadMarkAnswer::Failed)
    );
    let requests = server.finish();
    for request in &requests {
        assert!(!request.to_ascii_lowercase().contains("cf-access-token"));
    }
}
