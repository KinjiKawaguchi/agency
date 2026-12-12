//! The pages that draw an author's mock and a request's page: each its own policy, and never the page that carries the write token.
mod common;

use common::{alice, get, TOKEN};

const RELAY_POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; img-src data:; media-src data:; font-src data:; form-action 'none'; base-uri 'none'; frame-ancestors 'self'; sandbox allow-scripts";

const PAGE_RELAY_POLICY: &str = "default-src 'none'; script-src 'self' 'unsafe-inline' 'unsafe-eval'; style-src 'unsafe-inline'; img-src data: blob:; media-src data: blob:; font-src data:; connect-src 'none'; form-action 'none'; base-uri 'none'; frame-ancestors 'self'; sandbox allow-scripts";

#[tokio::test]
async fn the_relay_page_is_served_under_its_own_policy() {
    let (alice, _) = alice().await;
    let response = get(&alice, "/frame/mock.html").send().await.unwrap();
    assert_eq!(response.status(), 200);
    let headers = response.headers();
    assert_eq!(headers["content-security-policy"], RELAY_POLICY);
    assert_eq!(headers["content-type"], "text/html; charset=utf-8");
    assert_eq!(headers["x-content-type-options"], "nosniff");
    assert_eq!(headers["referrer-policy"], "no-referrer");
    assert_eq!(headers["cache-control"], "no-store");
}

#[tokio::test]
async fn the_relay_page_plays_sound_from_data_and_from_nowhere_else() {
    let (alice, _) = alice().await;
    let response = get(&alice, "/frame/mock.html").send().await.unwrap();
    let policy = response.headers()["content-security-policy"]
        .to_str()
        .unwrap();
    let media: Vec<&str> = policy
        .split(';')
        .map(str::trim)
        .filter(|directive| directive.starts_with("media-src"))
        .collect();
    assert_eq!(media, ["media-src data:"], "{policy}");
    assert!(policy.starts_with("default-src 'none';"), "{policy}");
}

#[tokio::test]
async fn the_relay_page_gives_every_feature_to_no_one() {
    let (alice, _) = alice().await;
    let response = get(&alice, "/frame/mock.html").send().await.unwrap();
    let policy = response.headers()["permissions-policy"].to_str().unwrap();
    assert!(!policy.contains("self"), "{policy}");
    for feature in ["camera", "microphone", "geolocation", "payment", "usb"] {
        assert!(
            policy.contains(&format!("{feature}=()")),
            "{feature}: {policy}"
        );
    }
}

#[tokio::test]
async fn the_relay_page_never_carries_the_write_token() {
    let (alice, _) = alice().await;
    let text = get(&alice, "/frame/mock.html")
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(!text.contains(TOKEN), "the token reached the relay page");
    assert!(
        text.contains("__AGENCY_TOKEN__"),
        "the relay page is served as built, with nothing filled in"
    );
}

#[tokio::test]
async fn the_relay_script_and_every_other_page_keep_the_page_policy() {
    let (alice, _) = alice().await;
    for path in ["/frame/mock.js", "/frame/page.js", "/", "/assets/app.js"] {
        let response = get(&alice, path).send().await.unwrap();
        assert_eq!(response.status(), 200, "{path}");
        let policy = response.headers()["content-security-policy"]
            .to_str()
            .unwrap();
        assert!(
            policy.contains("frame-ancestors 'none'"),
            "{path}: {policy}"
        );
        assert_eq!(
            response.headers()["permissions-policy"],
            "microphone=(self)",
            "{path}"
        );
    }
}

#[tokio::test]
async fn a_relay_path_without_its_extension_is_a_route_and_gets_the_page_policy() {
    let (alice, _) = alice().await;
    let response = get(&alice, "/frame/mock").send().await.unwrap();
    let policy = response.headers()["content-security-policy"]
        .to_str()
        .unwrap()
        .to_string();
    assert!(policy.contains("frame-ancestors 'none'"), "{policy}");
    assert_ne!(policy, RELAY_POLICY);
}

#[tokio::test]
async fn the_page_relay_is_served_under_its_own_policy_and_the_mock_relay_keeps_its_own() {
    let (alice, _) = alice().await;
    let page = get(&alice, "/frame/page.html").send().await.unwrap();
    assert_eq!(page.status(), 200);
    let headers = page.headers();
    assert_eq!(headers["content-security-policy"], PAGE_RELAY_POLICY);
    assert_eq!(headers["content-type"], "text/html; charset=utf-8");
    assert_eq!(headers["x-content-type-options"], "nosniff");
    assert_eq!(headers["referrer-policy"], "no-referrer");
    assert_eq!(headers["cache-control"], "no-store");
    let mock = get(&alice, "/frame/mock.html").send().await.unwrap();
    assert_eq!(mock.headers()["content-security-policy"], RELAY_POLICY);
}

#[tokio::test]
async fn the_page_relay_lets_scripts_run_and_names_no_host_no_connection_and_no_frame() {
    let (alice, _) = alice().await;
    let response = get(&alice, "/frame/page.html").send().await.unwrap();
    let policy = response.headers()["content-security-policy"]
        .to_str()
        .unwrap();
    let directives: Vec<&str> = policy.split(';').map(str::trim).collect();
    assert!(directives.contains(&"default-src 'none'"), "{policy}");
    assert!(directives.contains(&"connect-src 'none'"), "{policy}");
    assert!(directives.contains(&"frame-ancestors 'self'"), "{policy}");
    assert!(directives.contains(&"sandbox allow-scripts"), "{policy}");
    assert!(
        directives.contains(&"script-src 'self' 'unsafe-inline' 'unsafe-eval'"),
        "{policy}"
    );
    for forbidden in [
        "http:",
        "https:",
        "ws:",
        "wss:",
        "*",
        "frame-src",
        "child-src",
        "worker-src",
    ] {
        assert!(!policy.contains(forbidden), "{forbidden}: {policy}");
    }
}

#[tokio::test]
async fn the_page_relay_gives_every_feature_to_no_one_and_never_carries_the_write_token() {
    let (alice, _) = alice().await;
    let response = get(&alice, "/frame/page.html").send().await.unwrap();
    let policy = response.headers()["permissions-policy"]
        .to_str()
        .unwrap()
        .to_string();
    assert!(!policy.contains("self"), "{policy}");
    for feature in [
        "camera",
        "microphone",
        "geolocation",
        "payment",
        "usb",
        "display-capture",
        "clipboard-write",
        "fullscreen",
    ] {
        assert!(
            policy.contains(&format!("{feature}=()")),
            "{feature}: {policy}"
        );
    }
    let text = response.text().await.unwrap();
    assert!(!text.contains(TOKEN), "the token reached the page relay");
    assert!(text.contains("__AGENCY_TOKEN__"), "served as built");
}

#[tokio::test]
async fn a_page_relay_path_without_its_extension_is_a_route_and_gets_the_page_policy() {
    let (alice, _) = alice().await;
    let response = get(&alice, "/frame/page").send().await.unwrap();
    let policy = response.headers()["content-security-policy"]
        .to_str()
        .unwrap()
        .to_string();
    assert!(policy.contains("frame-ancestors 'none'"), "{policy}");
    assert_ne!(policy, PAGE_RELAY_POLICY);
}
