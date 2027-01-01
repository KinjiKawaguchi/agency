//! Whether this node connects to another node at an address that is not on the public internet: not unless its
//! configuration allows it (`federation.allowLocalOrigins`), whether the origin spells the address or a name resolves
//! to it, and a refused connection is never made.
use agency_adapters::peers::HttpPeers;
use agency_adapters::public_address::Lookup;
use agency_core::ports::{PeerError, Peers};
use agency_core::read_auth::ReadAuth;
use std::net::{SocketAddr, TcpListener};
use std::sync::Arc;

/// A listener on the loopback address, and a resolver that answers every name with its address.
fn listener_and_lookup() -> (TcpListener, SocketAddr, Lookup) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let address = listener.local_addr().unwrap();
    let lookup: Lookup = Arc::new(move |_host, _port| Box::pin(async move { Ok(vec![address]) }));
    (listener, address, lookup)
}

/// Reads a view from `origin` and says whether a connection reached the listener.
async fn is_connected(
    peers: &HttpPeers,
    origin: &str,
    listener: &TcpListener,
) -> (bool, PeerError) {
    let failure = peers
        .get_view(
            origin,
            "/api/teams/acme/app/view",
            &ReadAuth::default(),
            None,
        )
        .await
        .expect_err("nothing answers");
    // The listener never answers, so a request that got through is a failed read of its own.
    (listener.accept().is_ok(), failure)
}

#[tokio::test]
async fn a_name_that_resolves_to_a_local_address_is_not_connected_to() {
    let (listener, address, lookup) = listener_and_lookup();
    let peers = HttpPeers::resolving_with(false, lookup).unwrap();
    let (is_connected, failure) = is_connected(
        &peers,
        &format!("http://peer.example:{}", address.port()),
        &listener,
    )
    .await;
    assert!(!is_connected, "no connection was made");
    assert!(matches!(failure, PeerError::NotConnected(_)), "{failure:?}");
}

#[tokio::test]
async fn an_origin_that_spells_a_local_address_is_refused_before_a_request() {
    let (listener, address, lookup) = listener_and_lookup();
    let peers = HttpPeers::resolving_with(false, lookup).unwrap();
    for origin in [
        format!("http://127.0.0.1:{}", address.port()),
        format!("http://localhost:{}", address.port()),
        format!("http://[::1]:{}", address.port()),
    ] {
        let (is_connected, failure) = is_connected(&peers, &origin, &listener).await;
        assert!(!is_connected, "{origin}");
        let PeerError::NotConnected(said) = failure else {
            panic!("{origin}: {failure:?}")
        };
        assert!(
            said.contains("not an address on the public internet"),
            "{said}"
        );
    }
}

#[tokio::test]
async fn a_node_that_allows_local_origins_connects_to_them() {
    let (listener, address, lookup) = listener_and_lookup();
    let peers = HttpPeers::resolving_with(true, lookup).unwrap();
    for origin in [
        format!("http://peer.example:{}", address.port()),
        format!("http://127.0.0.1:{}", address.port()),
    ] {
        let (is_connected, _) = is_connected(&peers, &origin, &listener).await;
        assert!(is_connected, "{origin}");
    }
}
