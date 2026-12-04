mod common;

use agency_client_protocol::{prepare_message, ProtocolError};
use agency_proto::{Kind, Message, PublicKey, Signed};
use common::{text, vectors};
use serde_json::{json, Value};

fn prepare(
    body: String,
) -> Result<std::sync::Arc<agency_client_protocol::PreparedMessage>, ProtocolError> {
    prepare_message(
        body,
        "laptop".into(),
        text(&vectors()["device"], "publicKey"),
    )
}

#[test]
fn pinned_messages_complete_without_changing_the_signed_fields() {
    let vectors = vectors();
    for name in ["message", "messageWithReply", "messageP256"] {
        let vector = &vectors[name];
        let key = if name == "messageP256" {
            text(vector, "publicKey")
        } else {
            text(&vectors["device"], "publicKey")
        };
        let body = text(vector, "canonical");
        let prepared = prepare_message(body.clone(), text(vector, "signer"), key.clone()).unwrap();
        assert_eq!(
            prepared.signing_text(),
            format!("agency/v1/message\n{body}").as_bytes()
        );
        let document = prepared.completed(text(vector, "signature")).unwrap();
        let signed: Signed<Message> = serde_json::from_str(&document).unwrap();
        assert_eq!(
            serde_json::to_value(&signed.body).unwrap(),
            serde_json::from_str::<Value>(&body).unwrap()
        );
        assert_eq!(signed.signer.as_str(), text(vector, "signer"));
        assert!(signed.unit.is_none() && signed.sequence.is_none());
        assert!(signed.verify(Kind::Message, &PublicKey::try_from(key).unwrap()));
        assert_eq!(
            document,
            agency_proto::canonical::canonical_of(&signed).unwrap()
        );
    }
}

#[test]
fn a_signature_for_another_field_kind_or_key_never_completes() {
    let vectors = vectors();
    let vector = &vectors["messageP256"];
    let body: Value = serde_json::from_str(&text(vector, "canonical")).unwrap();
    for (field, value) in [
        ("id", json!("01010101010101010101010101010101")),
        ("org", json!("other")),
        ("team", json!("other")),
        ("to", json!("other")),
        ("account", json!("other")),
        ("text", json!("Another message")),
        ("at", json!("2026-11-29T12:01:00Z")),
        ("inReplyTo", json!("reply-2")),
    ] {
        assert_ne!(body.get(field), Some(&value));
        let mut changed = body.clone();
        changed[field] = value;
        let prepared = prepare_message(
            changed.to_string(),
            text(vector, "signer"),
            text(vector, "publicKey"),
        )
        .unwrap();
        assert_eq!(
            prepared.completed(text(vector, "signature")),
            Err(ProtocolError::InvalidSignature)
        );
    }
    let wrong_key = prepare(text(vector, "canonical")).unwrap();
    assert_eq!(
        wrong_key.completed(text(vector, "signature")),
        Err(ProtocolError::InvalidSignature)
    );
    let prepared = prepare_message(
        text(vector, "canonical"),
        text(vector, "signer"),
        text(vector, "publicKey"),
    )
    .unwrap();
    assert_eq!(
        prepared.completed(text(&vectors["p256Device"], "commentSignature")),
        Err(ProtocolError::InvalidSignature)
    );
}

#[test]
fn returned_signing_bytes_are_a_copy_and_bad_signatures_never_complete() {
    let vector = &vectors()["message"];
    let prepared = prepare(text(vector, "canonical")).unwrap();
    let mut bytes = prepared.signing_text();
    bytes.fill(0);
    assert_ne!(prepared.signing_text(), bytes);
    assert!(prepared.completed(text(vector, "signature")).is_ok());
    for signature in [
        String::new(),
        "A".repeat(88),
        "?".repeat(88),
        "x".repeat(1000),
        text(vector, "signature").trim_end_matches('=').into(),
    ] {
        assert_eq!(
            prepared.completed(signature),
            Err(ProtocolError::InvalidSignature)
        );
    }
}

#[test]
fn closed_message_schema_refuses_ambiguous_and_ill_typed_json() {
    let body = text(&vectors()["message"], "canonical");
    assert!(prepare(body.clone()).is_ok());
    for changed in [
        format!("{{\"extra\":true,{}", &body[1..]),
        format!("{{\"to\":\"other\",{}", &body[1..]),
        format!("{{\"\\u0074o\":\"other\",{}", &body[1..]),
        format!("{{\"inReplyTo\":null,\"inReplyTo\":null,{}", &body[1..]),
        body.replace("\"org\":\"acme\"", "\"org\":[]"),
        format!("[{body}]"),
        format!("{body} false"),
    ] {
        assert!(matches!(
            prepare(changed),
            Err(ProtocolError::InvalidMessage)
        ));
    }
}

#[test]
fn protocol_shape_checks_refuse_invalid_text_target_reply_and_time() {
    let body: Value = serde_json::from_str(&text(&vectors()["message"], "canonical")).unwrap();
    assert!(prepare(body.to_string()).is_ok());
    for (field, value) in [
        ("to", json!("../other")),
        ("inReplyTo", json!("INVALID")),
        ("at", json!("not-a-time")),
        ("org", json!("INVALID")),
        ("id", json!("short")),
        ("text", json!(" \n\t")),
        ("text", json!("a\rb")),
        ("text", json!("a\u{202e}b")),
        ("text", json!("a".repeat(4001))),
    ] {
        let mut changed = body.clone();
        changed[field] = value;
        assert!(matches!(
            prepare(changed.to_string()),
            Err(ProtocolError::InvalidMessage)
        ));
    }
}

#[test]
fn input_bound_accepts_maximum_escaped_unicode_but_refuses_larger_json() {
    let mut body: Value = serde_json::from_str(&text(&vectors()["message"], "canonical")).unwrap();
    body["text"] = json!("🙏".repeat(4000));
    let escaped = body.to_string().replace('🙏', "\\ud83d\\ude4f");
    assert!(prepare(escaped).is_ok());
    assert!(matches!(
        prepare(format!("{}{body}", " ".repeat(65537))),
        Err(ProtocolError::InvalidMessage)
    ));
}

#[test]
fn json_byte_limit_includes_exactly_64_kib() {
    let body = text(&vectors()["message"], "canonical");
    let padded = format!("{}{body}", " ".repeat(65_536 - body.len()));
    assert_eq!(padded.len(), 65_536);
    assert!(prepare(padded.clone()).is_ok());
    assert!(matches!(
        prepare(format!(" {padded}")),
        Err(ProtocolError::InvalidMessage)
    ));
}

#[test]
fn signer_and_key_errors_are_fixed_and_do_not_include_the_input() {
    let body = text(&vectors()["message"], "canonical");
    assert!(prepare(body.clone()).is_ok());
    for signer in ["", "../private-signer", "INVALID"] {
        let result = prepare_message(
            body.clone(),
            signer.into(),
            text(&vectors()["device"], "publicKey"),
        );
        assert!(matches!(result, Err(ProtocolError::InvalidSigner)));
    }
    let result = prepare_message(body, "laptop".into(), "private-input".into());
    assert!(matches!(result, Err(ProtocolError::InvalidPublicKey)));
    assert_eq!(ProtocolError::InvalidMessage.to_string(), "Invalid message");
}
