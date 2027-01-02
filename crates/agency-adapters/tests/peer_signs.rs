//! Whether a failed request says that the other node is silent: an answer that came, whatever it is, is no silence, and
//! a node that this one did not connect to was not asked (docs/protocol.md, "Which part of the way is silent").
use agency_adapters::peers::{HttpPeers, MAX_ANSWER_BYTES};
use agency_adapters::public_address::Lookup;
use agency_core::ports::{PeerError, Peers, Sign};
use agency_core::read_auth::ReadAuth;
use std::io::{Read, Write};
use std::sync::Arc;

async fn read(peers: &HttpPeers, origin: &str) -> PeerError {
    let path = "/fed/v1/teams/acme/app/view";
    let auth = ReadAuth::default();
    let read = peers.get_view(origin, path, &auth, None);
    read.await.expect_err("the read fails")
}

/// What comes of a read of a node that writes `answer` to the connection and closes it.
async fn after(answer: String) -> PeerError {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let _ = stream.read(&mut [0u8; 4096]);
        let _ = stream.write_all(answer.as_bytes());
    });
    read(&HttpPeers::new(true).unwrap(), &origin).await
}

fn http(status: &str, length: usize, body: &str) -> String {
    format!("HTTP/1.1 {status}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}")
}

#[tokio::test]
async fn an_answer_that_cannot_be_read_is_an_answer() {
    let answers = [
        ("no JSON", http("200 OK", 5, "hello")),
        ("too long", http("200 OK", MAX_ANSWER_BYTES + 1, "")),
        ("broken off", http("200 OK", 50, "{")),
        (
            "a refusal",
            http("500 Internal Server Error", 16, r#"{"error":"busy"}"#),
        ),
    ];
    for (what, answer) in answers {
        let failure = after(answer).await;
        assert_eq!(failure.sign(), Sign::Answered, "{what}: {failure:?}");
    }
}

#[tokio::test]
async fn no_answer_and_a_proxys_answer_for_a_node_that_is_down_are_silence() {
    for answer in [String::new(), http("502 Bad Gateway", 0, "")] {
        let failure = after(answer.clone()).await;
        assert_eq!(failure.sign(), Sign::Silent, "{answer:?}: {failure:?}");
        assert!(failure.may_have_acted(), "{answer:?}: {failure:?}");
    }
    let refused = read(&HttpPeers::new(true).unwrap(), "http://127.0.0.1:1").await;
    assert_eq!(refused.sign(), Sign::Silent, "{refused:?}");
    assert!(!refused.may_have_acted(), "{refused:?}");
}

/// A name that is not known, or only to this node's own network: no one was asked.
#[tokio::test]
async fn a_node_without_an_address_was_not_asked() {
    let unknown: Lookup =
        Arc::new(|_, _| Box::pin(async { Err(std::io::Error::other("unknown")) }));
    let inside: Lookup =
        Arc::new(|_, _| Box::pin(async { Ok(vec!["10.0.0.1:0".parse().unwrap()]) }));
    let cases = [
        HttpPeers::resolving_with(true, unknown.clone()).unwrap(),
        HttpPeers::resolving_with(false, unknown).unwrap(),
        HttpPeers::resolving_with(false, inside).unwrap(),
    ];
    for (case, peers) in cases.iter().enumerate() {
        let failure = read(peers, "https://web.example").await;
        assert_eq!(failure.sign(), Sign::Nothing, "{case}: {failure:?}");
    }
    let local = read(&HttpPeers::new(false).unwrap(), "http://127.0.0.1:1").await;
    assert_eq!(local.sign(), Sign::Nothing, "{local:?}");
}
