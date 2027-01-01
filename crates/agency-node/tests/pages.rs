//! The web client's files and pages: a missing file is 404, and only a client route gets the page,
//! which carries the write token.
mod common;

use common::{alice, get, APP_COMPRESSED, TOKEN};
use reqwest::header::{
    HeaderMap, ACCEPT_ENCODING, ACCEPT_RANGES, CONTENT_ENCODING, CONTENT_LENGTH, DATE, ETAG, VARY,
};

#[tokio::test]
async fn a_missing_file_is_not_found_and_only_a_route_gets_the_page() {
    let (alice, _) = alice().await;
    let fetch = |path: &'static str| {
        let request = get(&alice, path);
        async move {
            let response = request.send().await.unwrap();
            let status = response.status().as_u16();
            let content_type = response.headers()["content-type"]
                .to_str()
                .unwrap()
                .to_owned();
            (status, content_type, response.text().await.unwrap())
        }
    };

    let (status, content_type, _) = fetch("/assets/app.js").await;
    assert_eq!(
        (status, content_type.as_str()),
        (200, "text/javascript; charset=utf-8")
    );

    for missing in [
        "/assets/app-0ld0ld.js",
        "/assets/missing.css",
        "/assets/none",
        // Outside assets/ and icons/, so each is caught by its extension alone.
        "/app.js.map",
        "/worker.mjs",
        "/inter.woff2",
        "/logo.svg",
        "/favicon.ico",
        "/data.json",
        "/missing.css",
        "/missing.png",
        "/icons/icon-192.png",
        "/icons/none",
        "/sw.js",
        "/manifest.webmanifest",
        "/offline.html",
        "/robots.txt",
    ] {
        let (status, content_type, body) = fetch(missing).await;
        assert_eq!(status, 404, "{missing}");
        assert!(
            content_type.starts_with("text/plain"),
            "{missing}: {content_type}"
        );
        assert!(
            !body.contains(TOKEN),
            "{missing}: the write token stays out of it"
        );
    }

    for route in [
        "/",
        "/index.html",
        "/desk",
        "/org",
        "/requests/r-20261124.1",
        "/people/acme.app",
    ] {
        let (status, content_type, body) = fetch(route).await;
        assert_eq!(status, 200, "{route}");
        assert!(content_type.starts_with("text/html"), "{route}");
        assert!(body.contains(TOKEN), "{route}: a route gets the page");
    }
}

/// What a browser says it reads.
const BROWSER: &str = "gzip, deflate, br, zstd";

/// The headers of an answer without those that differ because its body does, or from one second to the next.
fn lasting(headers: &HeaderMap) -> HeaderMap {
    let mut kept = headers.clone();
    for name in [CONTENT_ENCODING, CONTENT_LENGTH, DATE] {
        kept.remove(name);
    }
    kept
}

#[tokio::test]
async fn a_script_is_sent_compressed_to_a_client_that_reads_it_and_plain_to_another() {
    let (alice, _) = alice().await;
    let fetch = |reads: Option<&'static str>| {
        let request = get(&alice, "/assets/app.js");
        async move {
            let request = match reads {
                Some(codings) => request.header(ACCEPT_ENCODING, codings),
                None => request,
            };
            let response = request.send().await.unwrap();
            assert_eq!(response.status(), 200, "{reads:?}");
            let headers = response.headers().clone();
            (headers, response.bytes().await.unwrap())
        }
    };

    let (compressed, bytes) = fetch(Some(BROWSER)).await;
    assert_eq!(compressed[CONTENT_ENCODING], "gzip");
    assert_eq!(bytes, APP_COMPRESSED);

    for reads in [None, Some("br"), Some("*"), Some("gzip;q=0")] {
        let (plain, bytes) = fetch(reads).await;
        assert!(!plain.contains_key(CONTENT_ENCODING), "{reads:?}");
        assert_eq!(bytes, "console.log(1)", "{reads:?}");
        // The type, the policies and the rule for caches are the same either way, and so is what a cache tells them apart by.
        assert_eq!(plain[VARY], "accept-encoding", "{reads:?}");
        assert_eq!(lasting(&plain), lasting(&compressed), "{reads:?}");
    }
    assert_eq!(compressed["content-type"], "text/javascript; charset=utf-8");
    assert_eq!(compressed["cache-control"], "no-store");
    assert_eq!(compressed["x-content-type-options"], "nosniff");
    assert!(compressed.contains_key("content-security-policy"));
    // Either would have to differ between the two forms, so the node gives neither.
    for name in [ETAG, ACCEPT_RANGES] {
        assert!(!compressed.contains_key(&name), "{name}");
    }
}

#[tokio::test]
async fn a_style_sheet_the_build_did_not_compress_is_sent_plain() {
    let (alice, _) = alice().await;
    let response = get(&alice, "/assets/app.css")
        .header(ACCEPT_ENCODING, BROWSER)
        .send()
        .await
        .unwrap();
    assert!(!response.headers().contains_key(CONTENT_ENCODING));
    assert_eq!(response.headers()[VARY], "accept-encoding");
    assert_eq!(response.text().await.unwrap(), "a { color: red }");
}

#[tokio::test]
async fn nothing_with_a_token_or_of_an_account_is_sent_compressed() {
    let (alice, _) = alice().await;
    for path in ["/", "/index.html", "/desk", "/api/me", "/api/about"] {
        let response = get(&alice, path)
            .header(ACCEPT_ENCODING, BROWSER)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200, "{path}");
        assert!(!response.headers().contains_key(CONTENT_ENCODING), "{path}");
        // Read as text: the body is what it says, not bytes under a missing header.
        let body = response.text().await.unwrap();
        assert!(body.starts_with(['<', '{']), "{path}: {body}");
    }
}

#[tokio::test]
async fn neither_a_missing_script_nor_the_name_of_a_compressed_one_is_found() {
    let (alice, _) = alice().await;
    for path in ["/assets/app-0ld0ld.js", "/assets/app.js.gz"] {
        let response = get(&alice, path)
            .header(ACCEPT_ENCODING, BROWSER)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 404, "{path}");
        assert!(!response.headers().contains_key(CONTENT_ENCODING), "{path}");
        assert_eq!(response.text().await.unwrap(), "not found", "{path}");
    }
}
