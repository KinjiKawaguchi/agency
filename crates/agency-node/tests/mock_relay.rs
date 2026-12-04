//! The page that draws an author's mock: its own policy, and never the page that carries the write token.
mod common;

use common::{alice, get, TOKEN};

const RELAY_POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; img-src data:; media-src data:; font-src data:; form-action 'none'; base-uri 'none'; frame-ancestors 'self'; sandbox allow-scripts";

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
    for path in ["/frame/mock.js", "/", "/assets/app.js"] {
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
