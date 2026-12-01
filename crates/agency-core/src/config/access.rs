//! Cloudflare Access in front of the Client API.
use serde::{Deserialize, Serialize};

/// Cloudflare Access for requests that arrive through a tunnel or at the public host name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct AccessConfig {
    /// The public host name the tunnel serves, such as `agency.example.com`.
    pub public_host: String,
    /// The Zero Trust team domain, such as `acme.cloudflareaccess.com`.
    pub team_domain: String,
    /// The Access application's audience tag (64 hex characters).
    pub audience: String,
    /// Only this signed-in email may write: writes act for the node's account (they relay its
    /// decisions and device changes).
    pub owner_email: String,
    /// The iOS app that may receive the Access session after a sign-in outside its web view,
    /// `<team id>.<bundle id>`. Without it (or with a malformed one) there is no app association file, and the
    /// Apple app's ways in (the universal link, the scheme and the deprecated form) are off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_id: Option<String>,
    /// Whether the app may sign in through its custom scheme (`via=scheme`), for a host that is not in the app
    /// build's associated domains. Off by default: the scheme is delivered to the app that starts the sign-in,
    /// whatever app that is, so an app of someone else's on the owner's device could start it and redeem the
    /// owner's token; the universal link of `via=link` reaches only the app the association file names.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_scheme_sign_in: bool,
    /// The Android app that may receive the Access session through an App Link to `/app/callback`, which
    /// `/.well-known/assetlinks.json` names. Without it (or with a malformed one) the node serves no such file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub android_app: Option<AndroidApp>,
    /// Whether the desktop app may sign in through a loopback callback (`via=loopback`, RFC 8252), after the
    /// owner confirms it on a page of the node. Off by default: the callback reaches whatever program listens on
    /// the port the request names.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_loopback_sign_in: bool,
}

impl AccessConfig {
    pub fn new(
        public_host: impl Into<String>,
        team_domain: impl Into<String>,
        audience: impl Into<String>,
        owner_email: impl Into<String>,
    ) -> Self {
        Self {
            public_host: public_host.into(),
            team_domain: team_domain.into(),
            audience: audience.into(),
            owner_email: owner_email.into(),
            app_id: None,
            allow_scheme_sign_in: false,
            android_app: None,
            allow_loopback_sign_in: false,
        }
    }

    /// The same setting with the Apple app `<team id>.<bundle id>`, or without one.
    pub fn with_app_id(self, app_id: Option<String>) -> Self {
        Self { app_id, ..self }
    }

    /// The same setting with the custom scheme on or off.
    pub fn with_scheme_sign_in(self, allow: bool) -> Self {
        Self {
            allow_scheme_sign_in: allow,
            ..self
        }
    }

    /// The same setting with the loopback callback on or off.
    pub fn with_loopback_sign_in(self, allow: bool) -> Self {
        Self {
            allow_loopback_sign_in: allow,
            ..self
        }
    }

    /// The same setting with the Android app, or without one.
    pub fn with_android_app(self, android_app: Option<AndroidApp>) -> Self {
        Self {
            android_app,
            ..self
        }
    }
}

/// The Android app the App Link of the sign-in is for: its application id and the SHA-256 fingerprints of the
/// certificates it is signed with, as Play Console shows them (`AB:CD:…`, 32 pairs).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct AndroidApp {
    pub package: String,
    pub cert_fingerprints: Vec<String>,
}

impl AndroidApp {
    pub fn new(package: impl Into<String>, cert_fingerprints: Vec<String>) -> Self {
        Self {
            package: package.into(),
            cert_fingerprints,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = r#""publicHost":"agency.example.com","teamDomain":"acme.cloudflareaccess.com","audience":"a","ownerEmail":"alice@example.com""#;

    fn read(extra: &str) -> AccessConfig {
        serde_json::from_str(&format!("{{{BASE}{extra}}}")).unwrap()
    }

    #[test]
    fn the_apps_scheme_sign_in_is_off_unless_the_access_setting_turns_it_on() {
        let without = read("");
        assert!(
            !without.allow_scheme_sign_in,
            "a configuration from before keeps the scheme off"
        );
        assert!(!serde_json::to_string(&without)
            .unwrap()
            .contains("allowSchemeSignIn"));
        let with = read(",\"allowSchemeSignIn\":true");
        assert!(with.allow_scheme_sign_in);
        assert!(serde_json::to_string(&with)
            .unwrap()
            .contains("\"allowSchemeSignIn\":true"));
    }

    #[test]
    fn the_loopback_sign_in_is_off_unless_the_access_setting_turns_it_on() {
        let without = read("");
        assert!(!without.allow_loopback_sign_in);
        assert!(!serde_json::to_string(&without)
            .unwrap()
            .contains("allowLoopbackSignIn"));
        let with = read(",\"allowLoopbackSignIn\":true");
        assert_eq!(
            with,
            AccessConfig::new(
                "agency.example.com",
                "acme.cloudflareaccess.com",
                "a",
                "alice@example.com"
            )
            .with_loopback_sign_in(true)
        );
    }

    #[test]
    fn the_android_app_is_read_with_exactly_its_two_members() {
        let with =
            read(r#","androidApp":{"package":"com.example.agency","certFingerprints":["AB"]}"#);
        assert_eq!(
            with.android_app,
            Some(AndroidApp::new("com.example.agency", vec!["AB".into()]))
        );
        let unknown = format!(
            r#"{{{BASE},"androidApp":{{"package":"com.example.agency","certFingerprints":[],"other":1}}}}"#
        );
        assert!(serde_json::from_str::<AccessConfig>(&unknown).is_err());
        assert!(!serde_json::to_string(&read(""))
            .unwrap()
            .contains("androidApp"));
    }
}
