//! A proxy named in the environment of the node's process is not used by a client from `public_address::direct`, the
//! one web push and `checked_url` connect through: a proxy would resolve the name again, past the public rule. A test
//! binary of its own, since it sets the process's environment.
use agency_adapters::public_address::direct;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// A listener that counts the connections made to it and answers each with an empty 200.
async fn counting() -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let connections = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&connections);
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            count.fetch_add(1, Ordering::SeqCst);
            let mut bytes = vec![0; 8192];
            let _ = stream.read(&mut bytes).await;
            let _ = stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
        }
    });
    (format!("http://{address}"), connections)
}

#[tokio::test]
async fn a_proxy_in_the_environment_is_not_used() {
    let (target, reached) = counting().await;
    let (proxy, through_proxy) = counting().await;
    for name in [
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "ALL_PROXY",
        "http_proxy",
        "https_proxy",
        "all_proxy",
    ] {
        std::env::set_var(name, &proxy);
    }
    for name in ["NO_PROXY", "no_proxy"] {
        std::env::remove_var(name);
    }
    // Without `direct`, the same client goes through the proxy: the check below is not vacuous.
    let plain = reqwest::Client::builder().build().unwrap();
    assert!(plain.get(format!("{target}/")).send().await.is_ok());
    assert_eq!(
        through_proxy.load(Ordering::SeqCst),
        1,
        "the environment names the proxy"
    );
    assert_eq!(reached.load(Ordering::SeqCst), 0);

    let client = direct(reqwest::Client::builder()).build().unwrap();
    assert!(client.get(format!("{target}/")).send().await.is_ok());

    assert_eq!(reached.load(Ordering::SeqCst), 1, "the target was reached");
    assert_eq!(
        through_proxy.load(Ordering::SeqCst),
        1,
        "the proxy was used"
    );
}
