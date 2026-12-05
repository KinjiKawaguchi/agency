//! The Android app's sign-in: `assetlinks.json` from `access.androidApp`, served outside Access at its exact
//! path, and the handoff's `via=link` on a node that names only the Android app.
mod common;

use agency_core::config::{AccessConfig, AndroidApp};
use common::access::{access_token, behind_access_with, PUBLIC_HOST};
use common::handoff::*;
use common::Running;
use reqwest::StatusCode;
use serde_json::{json, Value};

const PACKAGE: &str = "com.example.agency";
const FINGERPRINT: &str = "14:6D:E9:83:C5:73:06:50:D8:EE:B9:95:2F:34:FC:64:16:A0:83:42:E6:1D:BE:A8:8A:04:96:B2:3F:CF:44:E5";
const UPLOAD_KEY: &str = "AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99";
const ASSET_LINKS: &str = "/.well-known/assetlinks.json";

fn android(package: &str, fingerprints: &[&str]) -> AndroidApp {
    AndroidApp::new(
        package,
        fingerprints.iter().map(|one| (*one).to_owned()).collect(),
    )
}

/// alice's node behind Access that names only the Android app.
async fn android_only() -> Running {
    behind_access_with(|access| {
        access.with_android_app(Some(android(PACKAGE, &[FINGERPRINT, UPLOAD_KEY])))
    })
    .await
}

#[tokio::test]
async fn the_asset_links_file_is_fixed_json_served_without_signing_in() {
    let running = android_only().await;
    for builder in [
        request(&running, ASSET_LINKS)
            .header("host", PUBLIC_HOST)
            .header("cf-ray", "1"),
        request(
            &running,
            &format!("{ASSET_LINKS}?x=https://evil.example.com"),
        ),
    ] {
        let response = builder.send().await.unwrap();
        assert_eq!(response.status(), 200, "no redirect, no sign-in");
        assert_eq!(
            header(response.headers(), "content-type"),
            Some("application/json")
        );
        let body: Value = response.json().await.unwrap();
        assert_eq!(
            body,
            json!([{
                "relation": ["delegate_permission/common.handle_all_urls"],
                "target": {
                    "namespace": "android_app",
                    "package_name": PACKAGE,
                    "sha256_cert_fingerprints": [FINGERPRINT, UPLOAD_KEY],
                },
            }])
        );
    }
}

#[tokio::test]
async fn only_the_exact_paths_of_the_two_files_are_outside_access() {
    let running = android_only().await;
    for path in [
        "/.well-known/assetlinks.json/x",
        "/.well-known/assetlinks.jsonx",
        "/.well-known/assetlinks",
        "/.well-known/apple-app-site-association/x",
        "/.well-known/security.txt",
        "/.well-known/",
    ] {
        let through_tunnel = request(&running, path)
            .header("host", PUBLIC_HOST)
            .header("cf-ray", "1");
        assert_eq!(
            status(through_tunnel).await,
            StatusCode::FORBIDDEN,
            "{path}: behind Access like every other path"
        );
    }
}

#[tokio::test]
async fn a_node_that_names_only_the_android_app_hands_over_through_the_link() {
    let running = android_only().await;
    let response = handoff(&running, &query(VERIFIER, "link"), "alice@example.com")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    let location = header(response.headers(), "location").unwrap().to_owned();
    let code = code_of(&location);
    assert_eq!(
        location,
        format!("https://{PUBLIC_HOST}/app/callback#code={code}&state={STATE}")
    );
    let redeemed = redeem(&running, &code, VERIFIER, "203.0.113.7")
        .send()
        .await
        .unwrap();
    assert_eq!(redeemed.status(), 200);
    let body: Value = redeemed.json().await.unwrap();
    assert_eq!(
        body,
        json!({ "token": access_token("alice@example.com", |_| {}) })
    );

    assert_eq!(
        status(request(&running, ASSOCIATION)).await,
        StatusCode::NOT_FOUND,
        "no Apple app, no Apple file"
    );
    let stranger = handoff(&running, &query(VERIFIER, "link"), "mallory@example.com");
    assert_eq!(
        status(stranger).await,
        StatusCode::FORBIDDEN,
        "the owner only"
    );
    let local = request(
        &running,
        &format!("/app/handoff?{}", query(VERIFIER, "link")),
    );
    assert_eq!(
        status(local).await,
        StatusCode::FORBIDDEN,
        "no Access sign-in"
    );
}

#[tokio::test]
async fn the_scheme_stays_the_apple_apps_and_state_alone_is_no_form() {
    let running = behind_access_with(|access| {
        access
            .with_android_app(Some(android(PACKAGE, &[FINGERPRINT])))
            .with_scheme_sign_in(true)
    })
    .await;
    let scheme = handoff(&running, &query(VERIFIER, "scheme"), "alice@example.com")
        .send()
        .await
        .unwrap();
    assert_eq!(scheme.status(), StatusCode::BAD_REQUEST);
    assert!(header(scheme.headers(), "location").is_none());
    let said = scheme.text().await.unwrap();
    assert!(
        said.contains("access.appId"),
        "names what is missing: {said}"
    );
    assert!(
        !said.contains("allowSchemeSignIn"),
        "the setting is on, so it is not what the owner is told to set: {said}"
    );

    let state_alone = handoff(&running, &format!("state={STATE}"), "alice@example.com")
        .send()
        .await
        .unwrap();
    assert_eq!(state_alone.status(), StatusCode::BAD_REQUEST);
    assert!(header(state_alone.headers(), "location").is_none());
    assert!(state_alone.text().await.unwrap().contains("challenge"));
}

#[tokio::test]
async fn without_a_well_formed_android_app_there_is_no_file_and_no_handoff() {
    let lower = FINGERPRINT.to_lowercase();
    for app in [
        android(PACKAGE, &[]),
        android("agency", &[FINGERPRINT]),
        android("com.example.1agency", &[FINGERPRINT]),
        android(PACKAGE, &[&lower]),
        android(PACKAGE, &[&FINGERPRINT.replace(':', "")]),
        android(PACKAGE, &[FINGERPRINT; 9]),
    ] {
        let label = format!("{app:?}");
        let running = behind_access_with(|access| access.with_android_app(Some(app))).await;
        let file = request(&running, ASSET_LINKS).header("cf-ray", "1");
        assert_eq!(status(file).await, StatusCode::NOT_FOUND, "{label}");
        let handed = handoff(&running, &query(VERIFIER, "link"), "alice@example.com");
        assert_eq!(status(handed).await, StatusCode::NOT_FOUND, "{label}");
        let redeemed = redeem(&running, &"A".repeat(43), VERIFIER, "203.0.113.7");
        assert_eq!(status(redeemed).await, StatusCode::NOT_FOUND, "{label}");
        let log = std::fs::read_to_string(running.data_dir().join("logs/node.jsonl")).unwrap();
        assert!(
            log.contains("the access androidApp is malformed"),
            "{label}: the owner is told why"
        );
    }
    let none = behind_access_with(|access: AccessConfig| access).await;
    let file = request(&none, ASSET_LINKS).header("cf-ray", "1");
    assert_eq!(
        status(file).await,
        StatusCode::NOT_FOUND,
        "no setting, no file"
    );
}
