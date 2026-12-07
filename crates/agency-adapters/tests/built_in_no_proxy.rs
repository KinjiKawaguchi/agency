//! A proxy named in the environment of the node's process is not used by the client of a plugin built into the node:
//! a proxy would resolve the name again, past the origin the plugin's section fixes. A test binary of its own, since it
//! sets the process's environment.
use agency_adapters::built_in_http::{Https, Origin};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// A listener that counts the connections made to it and answers each with an empty 200.
async fn counting() -> (u16, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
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
    (port, connections)
}

#[tokio::test]
async fn a_proxy_in_the_environment_is_not_used_by_a_built_in_plugins_client() {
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
        std::env::set_var(name, format!("http://127.0.0.1:{proxy}"));
    }
    for name in ["NO_PROXY", "no_proxy"] {
        std::env::remove_var(name);
    }
    // Without the rule, a plain client of the same url goes through the proxy: the check below is not vacuous.
    let plain = reqwest::Client::builder().build().unwrap();
    assert!(plain
        .get(format!("http://127.0.0.1:{target}/"))
        .send()
        .await
        .is_ok());
    assert_eq!(through_proxy.load(Ordering::SeqCst), 1);
    assert_eq!(reached.load(Ordering::SeqCst), 0);

    let https = Https::new(Origin::loopback_for_tests(target), Duration::from_secs(5)).unwrap();
    let reply = https.get(&["x"], &[], None, "text/plain").await.unwrap();
    assert_eq!(reply.status, 200);
    assert_eq!(reached.load(Ordering::SeqCst), 1, "the target was reached");
    assert_eq!(
        through_proxy.load(Ordering::SeqCst),
        1,
        "the proxy was not used again"
    );
}
