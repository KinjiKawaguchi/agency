mod support;

use desktop_client::{
    ClientIdentity, DevelopmentTransport, Error, MAX_RESPONSE_BYTES, ReadClient, ReadRoute,
    ReadTransport,
};
use std::{
    io::{Read, Write},
    net::TcpStream,
    thread,
    time::Duration,
};
use support::{
    ABOUT, LOCAL, ME,
    server::{Server, response},
};

#[test]
fn development_http_reads_shared_fixtures_with_both_headers_on_every_request() {
    let server = Server::start(|request| {
        let path = request.split_whitespace().nth(1).unwrap();
        let body = match path {
            "/api/about" => ABOUT,
            "/api/me" => ME,
            support::TEAM_PATH => LOCAL,
            "/api/decisions?limit=200" => r#"{"entries":[]}"#,
            _ => panic!("unexpected read"),
        };
        response(200, body.as_bytes())
    });
    let identity = ClientIdentity::current("0.1.0", Some(7)).unwrap();
    let transport = DevelopmentTransport::new(&server.address).unwrap();
    let inbox = ReadClient::new(transport, identity.clone())
        .inbox()
        .unwrap();
    assert_eq!(inbox.requests().count(), 2);
    let requests = server.finish();
    assert_eq!(requests.len(), 4);
    assert!(requests[0].starts_with("GET /api/about HTTP/1.1\r\n"));
    for request in requests {
        let request = request.to_ascii_lowercase();
        assert!(request.contains(&format!("\r\nx-agency-client: {}\r\n", identity.header())));
        assert!(request.contains("\r\nx-agency-client-api: 1\r\n"));
        assert!(!request.contains("authorization:"));
    }
}

#[test]
fn redirects_never_reach_a_second_origin() {
    let other = Server::start(|_| response(200, ABOUT.as_bytes()));
    let destination = other.address.clone();
    let first = Server::start(move |_| {
        format!(
        "HTTP/1.1 302 Found\r\nLocation: {destination}/api/about\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    ).into_bytes()
    });
    let transport = DevelopmentTransport::new(&first.address).unwrap();
    assert!(matches!(
        transport.get(
            &ReadRoute::About,
            &ClientIdentity::current("0.1.0", None).unwrap()
        ),
        Err(Error::Redirect)
    ));
    assert_eq!(first.finish().len(), 1);
    assert!(other.finish().is_empty());
}

#[test]
fn response_limit_is_inclusive_and_an_excess_byte_is_refused() {
    let identity = ClientIdentity::current("0.1.0", None).unwrap();
    for size in [MAX_RESPONSE_BYTES, MAX_RESPONSE_BYTES + 1] {
        let reply = response(200, &vec![b'x'; size]);
        let server = Server::start(move |_| reply.clone());
        let result = DevelopmentTransport::new(&server.address)
            .unwrap()
            .get(&ReadRoute::About, &identity);
        if size == MAX_RESPONSE_BYTES {
            let response = result.expect("the exact limit is accepted");
            assert_eq!(response.body.len(), MAX_RESPONSE_BYTES);
        } else {
            assert!(matches!(result, Err(Error::ResponseTooLarge)));
        }
        assert_eq!(server.finish().len(), 1);
    }
}

#[test]
fn malformed_json_after_successful_http_is_a_failed_read() {
    let server = Server::start(|_| response(200, b"not json"));
    let transport = DevelopmentTransport::new(&server.address).unwrap();
    let client = ReadClient::new(transport, ClientIdentity::current("0.1.0", None).unwrap());
    assert_eq!(client.inbox().unwrap_err(), Error::InvalidResponse);
    assert_eq!(server.finish().len(), 1);
}

#[test]
fn the_test_server_reads_a_request_that_arrives_after_the_connection() {
    let server = Server::start(|_| response(200, b"{}"));
    let mut stream = TcpStream::connect(server.address.trim_start_matches("http://")).unwrap();
    // The server accepts before any byte arrives, and must still wait for the request.
    thread::sleep(Duration::from_millis(300));
    stream
        .write_all(b"GET /api/about HTTP/1.1\r\nHost: test\r\n\r\n")
        .unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
    assert_eq!(server.finish().len(), 1);
}
