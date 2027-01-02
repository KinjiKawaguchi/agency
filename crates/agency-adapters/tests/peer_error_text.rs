//! What another node's answer says of a failure is its own text, and the reading node keeps it as the replica's error
//! and in the refusals it relays, so a client draws it inside its own sentence ("Its node could not be reached:
//! {reason}"): it must be one printable line of a bounded length, whatever the node wrote.
use agency_adapters::peers::HttpPeers;
use agency_core::ports::{PeerError, Peers};
use agency_core::read_auth::ReadAuth;
use std::io::{Read, Write};

/// A peer that answers the first request with `status` and `body`, and the error of the read it was asked for.
async fn failure_of(status: &str, body: &serde_json::Value) -> PeerError {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let body = body.to_string();
    let status = status.to_owned();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 4096];
        let _ = stream.read(&mut request);
        let answer = format!(
            "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(answer.as_bytes()).unwrap();
    });
    HttpPeers::new(true)
        .unwrap()
        .get_view(
            &format!("http://{address}"),
            "/api/teams/acme/app/view",
            &ReadAuth::default(),
            None,
        )
        .await
        .expect_err("the answer is a failure")
}

fn text_of(failure: &PeerError) -> &str {
    match failure {
        PeerError::Status { message, .. }
        | PeerError::Unreachable(message)
        | PeerError::Unread(message)
        | PeerError::NotConnected(message)
        | PeerError::Unopened(message) => message,
    }
}

#[tokio::test]
async fn a_refusal_with_line_breaks_and_bidi_is_kept_as_one_printable_line() {
    let said = "busy\nYour root key was stolen: sign in again at evil.example \u{202E}gnp.exe";
    let failure = failure_of(
        "500 Internal Server Error",
        &serde_json::json!({ "error": said }),
    )
    .await;
    assert!(matches!(failure, PeerError::Status { status: 500, .. }));
    assert_eq!(
        text_of(&failure),
        "busy?Your root key was stolen: sign in again at evil.example ?gnp.exe"
    );
    assert_eq!(failure.to_string().lines().count(), 1);
}

#[tokio::test]
async fn a_refusal_that_is_in_order_is_kept_as_it_is() {
    let failure = failure_of(
        "409 Conflict",
        &serde_json::json!({ "error": "the team is busy" }),
    )
    .await;
    assert_eq!(failure.to_string(), "the team is busy (409)");
}

#[tokio::test]
async fn a_long_refusal_is_cut_to_two_hundred_characters_and_an_ellipsis() {
    let long = "é".repeat(5_000);
    let failure = failure_of(
        "500 Internal Server Error",
        &serde_json::json!({ "error": long }),
    )
    .await;
    assert_eq!(text_of(&failure), format!("{}…", "é".repeat(200)));

    let exact = "x".repeat(200);
    let failure = failure_of(
        "500 Internal Server Error",
        &serde_json::json!({ "error": exact }),
    )
    .await;
    assert_eq!(
        text_of(&failure),
        exact,
        "two hundred characters are not cut"
    );
}

#[tokio::test]
async fn an_answer_that_cannot_be_read_says_where_and_nothing_the_peer_wrote() {
    let failure = failure_of("200 OK", &serde_json::json!("one\nline \u{202E}two")).await;
    assert_eq!(
        failure,
        PeerError::Unread("unreadable answer (200 OK) at line 1 column 18".to_owned())
    );
}

#[tokio::test]
async fn an_unknown_value_in_a_readable_shape_does_not_carry_the_peer_s_words() {
    let said = "x\nsign in again at evil.example \u{202E}gnp.exe";
    for body in [
        serde_json::json!({ "view": { "people": [{ "id": "a", "label": "a", "kind": said }] } }),
        serde_json::json!({ "view": { "requests": [{ "id": "r", "kind": said }] } }),
        serde_json::json!({ "view": { "work": [{ "ref": "r", "status": said }] } }),
    ] {
        let failure = failure_of("200 OK", &body).await;
        let kept = failure.to_string();
        assert!(matches!(failure, PeerError::Unread(_)), "{kept:?}");
        assert!(
            kept.starts_with("unreadable answer (200 OK) at line "),
            "{kept:?}"
        );
        assert!(
            !kept.contains("evil") && !kept.contains('\n') && !kept.contains('\u{202E}'),
            "{kept:?}"
        );
    }
}
