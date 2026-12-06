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
async fn a_stopped_node_refuses_connections_and_keeps_its_port() {
    let (mut alice, _) = alice().await;
    let port = alice.port;

    alice.stop().await;
    assert!(
        std::net::TcpStream::connect(("127.0.0.1", port)).is_err(),
        "a node that is down answers"
    );
    let taken = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap_err();
    assert_eq!(
        taken.kind(),
        std::io::ErrorKind::AddrInUse,
        "the port was let go while the node was down"
    );

    alice.start().await;
    assert_eq!(alice.port, port);
    let (status, _) = body(get(&alice, "/api/about").send().await.unwrap()).await;
    assert_eq!(status, StatusCode::OK);
}

/// What the two helpers that restart a node behind Access do: a restart is the one that must never let the port go.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_restart_never_lets_the_port_go_to_a_test_that_binds_it_meanwhile() {
    let (mut alice, _) = alice().await;
    let port = alice.port;
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let watching = done.clone();
    // Another test, binding as fast as it can for as long as the node is restarted.
    let grabber = std::thread::spawn(move || {
        let mut grabbed = 0;
        while !watching.load(std::sync::atomic::Ordering::Relaxed) {
            if std::net::TcpListener::bind(("127.0.0.1", port)).is_ok() {
                grabbed += 1;
            }
        }
        grabbed
    });
    for _ in 0..100 {
        alice.restart().await;
    }
    done.store(true, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(
        grabber.join().unwrap(),
        0,
        "the port was let go in a restart"
    );
    let (status, _) = body(get(&alice, "/api/about").send().await.unwrap()).await;
    assert_eq!(status, StatusCode::OK);
}
