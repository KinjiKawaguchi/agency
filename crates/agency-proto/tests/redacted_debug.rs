//! A type that holds a secret value prints `<redacted>` in `Debug` in its place (agency#2981), so that a `{:?}`, an
//! `unwrap` or an `expect` never prints the value; the fields that are no secret are still shown.
use agency_proto::claim::ClaimInput;
use agency_proto::client::{PushSubscriptionInput, PushToken, PushTokenInput, Session};
use agency_proto::invite::Invite;
use agency_proto::{AccountKey, Id, JoinRequest};
use serde::de::DeserializeOwned;
use serde_json::json;

const SECRET: &str = "S3cretValue-4f9a0c2e51b7";

fn read<T: DeserializeOwned>(value: serde_json::Value) -> T {
    serde_json::from_value(value).expect("the value reads")
}

fn assert_redacted(shown: &str, secrets: &[&str], visible: &[&str]) {
    for secret in secrets {
        assert!(!shown.contains(secret), "{secret} is in {shown}");
    }
    assert!(shown.contains("<redacted>"), "{shown}");
    for text in visible {
        assert!(shown.contains(text), "{text} is not in {shown}");
    }
}

#[test]
fn a_session_does_not_print_its_write_token() {
    let session: Session = read(json!({ "writeToken": SECRET, "now": "2026-12-01T12:00:00Z" }));
    assert_redacted(
        &format!("{session:?}"),
        &[SECRET],
        &["Session", "2026-12-01T12:00:00Z"],
    );
}

#[test]
fn a_push_token_in_either_form_does_not_print_its_token() {
    let input: PushTokenInput =
        read(json!({ "token": SECRET, "environment": "sandbox", "label": "Phone" }));
    assert_redacted(
        &format!("{input:?}"),
        &[SECRET],
        &["PushTokenInput", "Phone", "Sandbox"],
    );
    let token: PushToken = read(json!({
        "id": "abc", "token": SECRET, "environment": "production", "label": "Phone",
        "registeredAt": "2026-12-01T12:00:00Z"
    }));
    assert_redacted(
        &format!("{token:?}"),
        &[SECRET],
        &["PushToken", "Phone", "abc"],
    );
}

#[test]
fn a_web_push_registration_does_not_print_its_endpoint_or_keys() {
    let (endpoint, p256dh, auth) = (
        format!("https://push.example/{SECRET}"),
        "P256dhKey-0001",
        "AuthSecret-0002",
    );
    let input: PushSubscriptionInput = read(json!({
        "endpoint": endpoint, "p256dh": p256dh, "auth": auth, "label": "Firefox"
    }));
    assert_redacted(
        &format!("{input:?}"),
        &[SECRET, &endpoint, p256dh, auth],
        &["PushSubscriptionInput", "Firefox"],
    );
}

#[test]
fn a_claim_input_and_an_invite_and_a_join_request_do_not_print_their_code() {
    let claim: ClaimInput =
        read(json!({ "code": SECRET, "publicKey": "k", "label": "Firefox", "signature": SECRET }));
    assert_redacted(&format!("{claim:?}"), &[SECRET], &["ClaimInput", "Firefox"]);

    let invite = Invite {
        node: "https://node.example".into(),
        org: Id::parse("acme").unwrap(),
        fp: "ab".repeat(16),
        code: SECRET.into(),
    };
    assert_redacted(
        &format!("{invite:?}"),
        &[SECRET],
        &["Invite", "https://node.example", "acme"],
    );

    let key = AccountKey::from_seed([7; 32]).public();
    let join: JoinRequest = read(json!({
        "org": "acme", "code": SECRET, "account": "bob", "label": "Bob",
        "publicKey": key.encoded(), "at": "2026-12-01T12:00:00Z"
    }));
    assert_redacted(
        &format!("{join:?}"),
        &[SECRET],
        &["JoinRequest", "bob", "Bob"],
    );
}
