mod common;

use agency_client_protocol::{prepare_envelope, ProtocolError};
use agency_proto::{Envelope, Kind, PublicKey, Signed};
use base64::{engine::general_purpose::STANDARD, Engine};
use common::{text, vectors};
use serde_json::Value;

fn complete_case(vector: &Value, key: String, signature: String, signer: String) {
    let body = text(vector, "canonical");
    let prepared = prepare_envelope(body.clone(), signer.clone(), key.clone()).unwrap();
    assert_eq!(
        prepared.signing_text(),
        format!("agency/v1/envelope\n{body}").as_bytes()
    );
    let signed: Signed<Envelope> =
        serde_json::from_str(&prepared.completed(signature.clone()).unwrap()).unwrap();
    assert_eq!(
        serde_json::to_value(&signed.body).unwrap(),
        serde_json::from_str::<Value>(&body).unwrap()
    );
    assert_eq!(signed.signer.as_str(), signer);
    assert_eq!(signed.signature, signature);
    assert!(signed.unit.is_none() && signed.sequence.is_none());
    assert!(signed.verify(Kind::Envelope, &PublicKey::try_from(key).unwrap()));
}

#[test]
fn both_key_kinds_complete_the_pinned_envelopes() {
    let vectors = vectors();
    for name in ["envelope", "commentEnvelope", "prioritizeEnvelope"] {
        let vector = &vectors[name];
        complete_case(
            vector,
            text(&vectors["device"], "publicKey"),
            text(vector, "signature"),
            text(vector, "signer"),
        );
    }
    let p256 = &vectors["p256Device"];
    complete_case(
        &vectors["commentEnvelope"],
        text(p256, "publicKey"),
        text(p256, "commentSignature"),
        text(p256, "deviceId"),
    );
}

#[test]
fn completion_refuses_signatures_for_another_body_kind_or_key() {
    let vectors = vectors();
    let vector = &vectors["commentEnvelope"];
    let p256 = &vectors["p256Device"];
    let body = text(vector, "canonical");
    let signature = text(p256, "commentSignature");
    let changed_body = body.replace("r-20260101-000000-abcd", "r-different");
    let wrong_key = text(&vectors["device"], "publicKey");
    for (body, key, signature) in [
        (changed_body, text(p256, "publicKey"), signature.clone()),
        (body.clone(), wrong_key, signature),
        (
            body,
            text(p256, "publicKey"),
            text(&vectors["messageP256"], "signature"),
        ),
    ] {
        let prepared = prepare_envelope(body, text(p256, "deviceId"), key).unwrap();
        assert_eq!(
            prepared.completed(signature),
            Err(ProtocolError::InvalidSignature)
        );
    }
}

#[test]
fn invalid_signatures_never_produce_a_document() {
    let vectors = vectors();
    let p256 = &vectors["p256Device"];
    let prepared = prepare_envelope(
        text(&vectors["commentEnvelope"], "canonical"),
        text(p256, "deviceId"),
        text(p256, "publicKey"),
    )
    .unwrap();
    let signature = text(p256, "commentSignature");
    let raw = STANDARD.decode(&signature).unwrap();
    let altered: Vec<_> = raw
        .iter()
        .enumerate()
        .map(|(index, &byte)| if index == 0 { byte ^ 1 } else { byte })
        .collect();
    for signature in [
        String::new(),
        "?".repeat(88),
        "A".repeat(1_000),
        signature.trim_end_matches('=').to_owned(),
        STANDARD.encode([0; 64]),
        STANDARD.encode(altered),
        STANDARD.encode(der_signature(&raw)),
    ] {
        assert_eq!(
            prepared.completed(signature),
            Err(ProtocolError::InvalidSignature)
        );
    }
}

fn der_signature(raw: &[u8]) -> Vec<u8> {
    let integers: Vec<_> = raw
        .chunks(32)
        .flat_map(|part| {
            let value: Vec<_> = part.iter().copied().skip_while(|&byte| byte == 0).collect();
            let padded = if value[0] & 0x80 != 0 {
                [vec![0], value].concat()
            } else {
                value
            };
            [vec![0x02, padded.len() as u8], padded].concat()
        })
        .collect();
    [vec![0x30, integers.len() as u8], integers].concat()
}

#[test]
fn changing_the_returned_bytes_cannot_change_the_prepared_body() {
    let vectors = vectors();
    let vector = &vectors["envelope"];
    let prepared = prepare_envelope(
        text(vector, "canonical"),
        text(vector, "signer"),
        text(&vectors["device"], "publicKey"),
    )
    .unwrap();
    let mut returned = prepared.signing_text();
    returned.fill(0);
    assert_ne!(prepared.signing_text(), returned);
    assert!(prepared.completed(text(vector, "signature")).is_ok());
}
