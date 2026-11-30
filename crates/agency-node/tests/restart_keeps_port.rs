//! A test node that is restarted for a change of its configuration to take effect keeps its port all the while: a port
//! let go in between can be handed to a test that binds port 0 and the node could not open it again (it did, for the
//! tests that restart a node behind Access, now and then).
mod common;

use common::{alice, body, get};
use reqwest::StatusCode;

#[tokio::test]
async fn a_paused_node_keeps_its_port_and_serves_on_it_again() {
    let (mut alice, _) = alice().await;
    let port = alice.port;

    alice.pause().await;
    let taken = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap_err();
    assert_eq!(
        taken.kind(),
        std::io::ErrorKind::AddrInUse,
        "the port was let go while the node was paused"
    );

    alice.start().await;
    assert_eq!(alice.port, port);
    let (status, answer) = body(get(&alice, "/api/about").send().await.unwrap()).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
}

#[tokio::test]
async fn a_stopped_node_lets_its_port_go_and_refuses_connections() {
    let (mut alice, _) = alice().await;
    let port = alice.port;

    alice.stop().await;
    assert!(
        std::net::TcpStream::connect(("127.0.0.1", port)).is_err(),
        "a node that is down answers"
    );

    alice.start().await;
    let (status, _) = body(get(&alice, "/api/about").send().await.unwrap()).await;
    assert_eq!(status, StatusCode::OK);
}
