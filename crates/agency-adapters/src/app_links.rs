//! Which native apps a node hands the Access session to, and the files that let each platform verify that the
//! callback on the node's host belongs to that app (docs/protocol.md, "App sign-in"): Apple's association file
//! for `access.appId`, and Android's `assetlinks.json` for `access.androidApp`. Both are fixed JSON from the
//! setting, served to anyone without an Access sign-in, since the platforms' verifiers fetch them signed out.
use crate::client_api::{refuse, Shared};
use crate::handoff::CALLBACK_PATH;
use agency_core::config::{AccessConfig, AndroidApp};
use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::{json, Value};

pub const ASSOCIATION_PATH: &str = "/.well-known/apple-app-site-association";
pub const ASSET_LINKS_PATH: &str = "/.well-known/assetlinks.json";
/// The longest Android application id read.
const MAX_PACKAGE: usize = 255;
/// The most signing certificates an Android app is listed with: its app-signing key and an upload key, with
/// room for a key rotation.
const MAX_FINGERPRINTS: usize = 8;
/// A SHA-256 fingerprint as Play Console shows it: 32 upper-case hex pairs joined by `:`.
const FINGERPRINT_LENGTH: usize = 32 * 3 - 1;

/// The app identifier, `<team id>.<bundle id>`: ten uppercase letters or digits, a dot, and a bundle
/// id of letters, digits, dots, and hyphens. A malformed value counts as none.
pub fn app_id(config: &AccessConfig) -> Option<&str> {
    let id = config.app_id.as_deref()?;
    let (team, bundle) = id.split_once('.')?;
    let is_team = team.len() == 10
        && team
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    let is_bundle = (1..=155).contains(&bundle.len())
        && bundle
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        && !bundle.starts_with('.')
        && !bundle.ends_with('.');
    (is_team && is_bundle).then_some(id)
}

/// The Android app, when its application id and every fingerprint are well formed and there are 1 to 8 of
/// them. A malformed setting counts as none.
pub fn android_app(config: &AccessConfig) -> Option<&AndroidApp> {
    let app = config.android_app.as_ref()?;
    let fingerprints = &app.cert_fingerprints;
    let is_well_formed = is_package(&app.package)
        && (1..=MAX_FINGERPRINTS).contains(&fingerprints.len())
        && fingerprints.iter().all(|one| is_fingerprint(one));
    is_well_formed.then_some(app)
}

/// An application id: two or more segments joined by `.`, each a letter followed by letters, digits or `_`.
fn is_package(package: &str) -> bool {
    let segments: Vec<&str> = package.split('.').collect();
    package.len() <= MAX_PACKAGE
        && segments.len() >= 2
        && segments.iter().all(|segment| {
            let mut bytes = segment.bytes();
            bytes
                .next()
                .is_some_and(|first| first.is_ascii_alphabetic())
                && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
}

fn is_fingerprint(text: &str) -> bool {
    text.len() == FINGERPRINT_LENGTH
        && text.bytes().enumerate().all(|(at, b)| {
            if at % 3 == 2 {
                b == b':'
            } else {
                b.is_ascii_digit() || (b'A'..=b'F').contains(&b)
            }
        })
}

fn access_config(api: &crate::client_api::ClientApi) -> Option<&AccessConfig> {
    api.access.as_ref()?.provider().access_config()
}

fn json_file(body: &Value) -> Response {
    let headers = [
        (header::CONTENT_TYPE, "application/json"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ];
    (StatusCode::OK, headers, body.to_string()).into_response()
}

/// The association file Apple's servers fetch without signing in. Without the app identifier setting there is
/// no such file.
pub(crate) async fn association(State(api): Shared) -> Response {
    let Some(id) = access_config(&api).and_then(app_id) else {
        return refuse(StatusCode::NOT_FOUND, "no such route");
    };
    json_file(&json!({
        "applinks": { "details": [{ "appIDs": [id], "components": [{ "/": CALLBACK_PATH }] }] },
        "webcredentials": { "apps": [id] },
    }))
}

/// The Digital Asset Links file Android's verifier fetches without signing in, so that the App Link to
/// `/app/callback` opens only the app it names. Without the Android app setting there is no such file.
pub(crate) async fn asset_links(State(api): Shared) -> Response {
    let Some(app) = access_config(&api).and_then(android_app) else {
        return refuse(StatusCode::NOT_FOUND, "no such route");
    };
    json_file(&json!([{
        "relation": ["delegate_permission/common.handle_all_urls"],
        "target": {
            "namespace": "android_app",
            "package_name": app.package,
            "sha256_cert_fingerprints": app.cert_fingerprints,
        },
    }]))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FINGERPRINT: &str = "14:6D:E9:83:C5:73:06:50:D8:EE:B9:95:2F:34:FC:64:16:A0:83:42:E6:1D:BE:A8:8A:04:96:B2:3F:CF:44:E5";

    fn with(package: &str, fingerprints: &[&str]) -> AccessConfig {
        let app = AndroidApp::new(
            package,
            fingerprints.iter().map(|one| (*one).to_owned()).collect(),
        );
        AccessConfig::new(
            "agency.example.com",
            "acme.cloudflareaccess.com",
            "a",
            "alice@example.com",
        )
        .with_android_app(Some(app))
    }

    #[test]
    fn an_android_app_is_an_application_id_and_one_to_eight_play_fingerprints() {
        assert!(android_app(&with("com.example.agency", &[FINGERPRINT])).is_some());
        assert!(android_app(&with("io.example.agency_app2", &[FINGERPRINT; 8])).is_some());
        for package in [
            "",
            "agency",
            "com..agency",
            ".com.agency",
            "com.agency.",
            "com.1agency",
            "com._agency",
            "com.exa-mple",
            "com.example agency",
            &format!("com.{}", "a".repeat(252)),
        ] {
            assert!(
                android_app(&with(package, &[FINGERPRINT])).is_none(),
                "{package:?}"
            );
        }
        assert!(android_app(&with(&format!("com.{}", "a".repeat(251)), &[FINGERPRINT])).is_some());
        assert!(
            android_app(&with("com.example.agency", &[])).is_none(),
            "no fingerprint"
        );
        assert!(android_app(&with("com.example.agency", &[FINGERPRINT; 9])).is_none());
        let lower = FINGERPRINT.to_lowercase();
        let short = &FINGERPRINT[..FINGERPRINT.len() - 3];
        let dashed = FINGERPRINT.replace(':', "-");
        let bare = FINGERPRINT.replace(':', "");
        let wrong = FINGERPRINT.replacen('D', "G", 1);
        for fingerprint in [lower.as_str(), short, &dashed, &bare, &wrong] {
            assert!(
                android_app(&with("com.example.agency", &[FINGERPRINT, fingerprint])).is_none(),
                "{fingerprint}"
            );
        }
    }
}
