//! Reads with the token the home node handed over (protocol, "App sign-in").
mod support;

use desktop_client::{
    ClientIdentity, Error, NodeOrigin, ReadClient, ReadRoute, ReadTransport, SignedInTransport,
    Token,
};
use proptest::prelude::*;
use support::{
    ABOUT, LOCAL, ME,
    server::{Server, response},
};

const TOKEN: &str = "eyJhbGciOiJSUzI1NiJ9.eyJzdWIiOiJhbGljZSJ9.c2lnbmF0dXJl";

fn identity() -> ClientIdentity {
    ClientIdentity::current("0.1.0", Some(7)).unwrap()
}

fn transport(address: &str, token: &str) -> SignedInTransport {
    SignedInTransport::new(
        NodeOrigin::new(address).unwrap(),
        Token::new(token).unwrap(),
    )
    .unwrap()
}

fn node() -> Server {
    Server::start(|request| {
        let body = match request.split_whitespace().nth(1).unwrap() {
            "/api/about" => ABOUT,
            "/api/me" => ME,
            support::TEAM_PATH => LOCAL,
            "/api/decisions?limit=200" => r#"{"entries":[]}"#,
            _ => panic!("unexpected read"),
        };
        response(200, body.as_bytes())
    })
}

#[test]
fn every_read_carries_the_token_and_both_identity_headers() {
    let server = node();
    let inbox = ReadClient::new(transport(&server.address, TOKEN), identity())
        .inbox()
        .unwrap();
    assert_eq!(inbox.requests().count(), 2);
    let requests = server.finish();
    assert_eq!(requests.len(), 4);
    for request in requests {
        let lower = request.to_ascii_lowercase();
        assert!(
            request.contains(&format!("\r\ncf-access-token: {TOKEN}\r\n")),
            "{request}"
        );
        assert!(lower.contains(&format!("\r\nx-agency-client: {}\r\n", identity().header())));
        assert!(lower.contains("\r\nx-agency-client-api: 1\r\n"));
        assert!(!lower.contains("authorization:"));
    }
}

#[test]
fn no_redirect_is_followed_so_no_second_origin_sees_the_token() {
    for status in [301, 302, 303, 307, 308] {
        let other = Server::start(|_| response(200, ABOUT.as_bytes()));
        let destination = other.address.clone();
        let first = Server::start(move |_| {
            format!(
                "HTTP/1.1 {status} Moved\r\nLocation: {destination}/api/about\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
            .into_bytes()
        });
        let read = transport(&first.address, TOKEN).get(&ReadRoute::About, &identity());
        assert!(matches!(read, Err(Error::Redirect)), "{status}");
        assert_eq!(first.finish().len(), 1, "{status}");
        assert!(
            other.finish().is_empty(),
            "{status} reached a second origin"
        );
    }
}

#[test]
fn a_token_is_visible_ascii_without_space_and_bounded() {
    let longest = "a".repeat(desktop_client::MAX_TOKEN_BYTES);
    assert!(Token::new(&longest).is_ok());
    let too_long = "a".repeat(desktop_client::MAX_TOKEN_BYTES + 1);
    for bad in ["", "a b", "a\tb", "a\nb", "a\u{7f}", "é", too_long.as_str()] {
        assert_eq!(
            Token::new(bad).unwrap_err(),
            Error::InvalidResponse,
            "{bad:?}"
        );
    }
}

#[test]
fn node_origins_are_https_or_a_local_http_node_and_nothing_else() {
    for good in [
        "https://home.example.com",
        "https://home.example.com:8443/",
        "http://127.0.0.1:4700",
        "http://[::1]:4700",
        "http://localhost:4700",
    ] {
        assert!(NodeOrigin::new(good).is_ok(), "{good}");
    }
    assert_eq!(
        NodeOrigin::new("https://home.example.com/").unwrap().text(),
        "https://home.example.com"
    );
    for bad in [
        "http://home.example.com",
        "https://home.example.com/path",
        "https://home.example.com/?q=x",
        "https://home.example.com/#x",
        "https://name:password@example.com",
        "https://alice@example.com",
        "file:///example",
        " https://example.com",
        "https://example.com\n",
    ] {
        assert_eq!(NodeOrigin::new(bad), Err(Error::InvalidAddress), "{bad:?}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]
    /// Whatever the token, the only place it leaves the app is the one header, once per read.
    #[test]
    fn a_token_is_never_shown_and_is_sent_only_in_its_header(token in "[!-~]{20,200}") {
        let unused = transport("http://127.0.0.1:4700", &token);
        let shown = format!("{unused:?} {:?}", Token::new(&token).unwrap());
        prop_assert!(!shown.contains(&token), "{shown}");
        let server = node();
        let read = transport(&server.address, &token).get(&ReadRoute::About, &identity());
        prop_assert!(read.is_ok());
        let requests = server.finish();
        prop_assert_eq!(requests.len(), 1);
        let line = format!("\r\ncf-access-token: {token}\r\n");
        prop_assert_eq!(requests[0].matches(&token).count(), 1, "{}", requests[0]);
        prop_assert!(requests[0].contains(&line));
        for error in [Error::Redirect, Error::Transport, Error::InvalidResponse, Error::InvalidAddress] {
            let text = format!("{error} {error:?}");
            prop_assert!(!text.contains(&token));
        }
    }
}
