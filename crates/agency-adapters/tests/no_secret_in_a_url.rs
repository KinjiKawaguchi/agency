//! What this node sends another node and what it says of a failure (agency#2980): an invite code travels in a header,
//! never in the URL, which proxies and logs keep; and the words of a request that did not go through carry no URL, since
//! they reach a log, a command's message and the last error of a parcel that a guest reads.
use agency_adapters::peers::{HttpPeers, INVITE_CODE};
use agency_core::ports::{DefinitionAccess, PeerError, Peers};
use agency_core::read_auth::ReadAuth;
use std::io::{Read, Write};

const CODE: &str = "S3cretCode-0123456789";
const PATH: &str = "/fed/v1/orgs/acme/definition";

/// A peer that records the first request it gets and answers it with 404.
fn recording_peer() -> (String, std::thread::JoinHandle<String>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let seen = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 4096];
        let length = stream.read(&mut request).unwrap();
        let answer = "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
        stream.write_all(answer.as_bytes()).unwrap();
        String::from_utf8_lossy(&request[..length]).into_owned()
    });
    (format!("http://{address}"), seen)
}

/// The address of a port nothing listens on.
fn dead_peer() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    format!("http://{address}")
}

fn peers() -> HttpPeers {
    HttpPeers::new(true).unwrap()
}

#[tokio::test]
async fn the_invite_code_of_a_definition_read_is_a_header_and_not_in_the_url() {
    let (node, seen) = recording_peer();
    let access = DefinitionAccess::InviteCode(CODE.into());
    let _ = peers().get_definition(&node, PATH, &access).await;
    let request = seen.join().unwrap();
    let first_line = request.lines().next().unwrap();
    assert_eq!(first_line, format!("GET {PATH} HTTP/1.1"), "{request}");
    let header = format!("{INVITE_CODE}: {CODE}");
    assert!(
        request
            .to_ascii_lowercase()
            .contains(&header.to_ascii_lowercase()),
        "{request}"
    );
}

fn assert_no_url(failure: &PeerError, node: &str) {
    let text = failure.to_string();
    assert!(matches!(failure, PeerError::Unreachable(_)), "{text}");
    for url_part in [
        node,
        node.trim_start_matches("http://"),
        "/fed/v1",
        "http",
        CODE,
    ] {
        assert!(!text.contains(url_part), "{url_part:?} is in {text:?}");
    }
}

#[tokio::test]
async fn a_request_that_did_not_go_through_says_nothing_of_the_url() {
    let node = dead_peer();
    let access = DefinitionAccess::InviteCode(CODE.into());
    let failure = peers()
        .get_definition(&node, PATH, &access)
        .await
        .expect_err("nothing listens there");
    assert_no_url(&failure, &node);

    let failure = peers()
        .get_view(
            &node,
            "/api/teams/acme/app/view",
            &ReadAuth::default(),
            None,
        )
        .await
        .expect_err("nothing listens there");
    assert_no_url(&failure, &node);
}

#[tokio::test]
async fn an_answer_cut_short_says_nothing_of_the_url() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let node = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 4096];
        let _ = stream.read(&mut request);
        let head = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 500\r\nconnection: close\r\n\r\n{";
        stream.write_all(head.as_bytes()).unwrap();
    });
    let access = DefinitionAccess::InviteCode(CODE.into());
    let failure = peers()
        .get_definition(&node, PATH, &access)
        .await
        .expect_err("the body ends before its length");
    assert_no_url(&failure, &node);
}
