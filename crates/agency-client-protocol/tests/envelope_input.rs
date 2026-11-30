mod common;

use agency_client_protocol::{prepare_envelope, ProtocolError};
use common::{text, vectors};
use serde_json::json;

fn rejects(body: String) {
    let vectors = vectors();
    let result = prepare_envelope(body, "laptop".into(), text(&vectors["device"], "publicKey"));
    assert!(matches!(result, Err(ProtocolError::InvalidEnvelope)));
}

#[test]
fn unknown_duplicate_and_ill_typed_fields_are_refused() {
    let body = text(&vectors()["envelope"], "canonical");
    for body in [
        format!("{{\"unknown\":true,{}", &body[1..]),
        format!("{{\"org\":\"other\",{}", &body[1..]),
        format!("{{\"\\u006frg\":\"acme\",{}", &body[1..]),
        body.replace("\"payload\":{", "\"payload\":{\"unknown\":true,"),
        body.replace("\"payload\":{", "\"payload\":{\"text\":\"hidden\","),
        body.replace("\"payload\":{", "\"payload\":{\"choice\":null,"),
        body.replace("\"choice\":\"ア\"", "\"choice\":1.0"),
        body.replace("\"org\":\"acme\"", "\"org\":{}"),
        body.replace("\"answer\"", "\"message\""),
        body.replace("\"text\":\"\"", "\"text\":[[[[[]]]]]"),
        format!("[{body}]"),
        format!("{body} true"),
    ] {
        rejects(body);
    }
}

#[test]
fn protocol_shape_validation_runs_before_preparing_bytes() {
    let body = text(&vectors()["envelope"], "canonical");
    for body in [
        body.replace("r-20260101-000000-abcd", "../request"),
        body.replace("2026-11-24T12:00:00Z", "not-a-time"),
        body.replace("\"alice\"", "\"ALICE\""),
        body.replace("\"choice\":\"ア\",", ""),
        body.replace("\"ア\"", &format!("\"{}\"", "x".repeat(21))),
        body.replace(
            "\"text\":\"\"",
            &format!("\"text\":\"{}\"", "x".repeat(4_001)),
        ),
    ] {
        rejects(body);
    }
}

#[test]
fn bounded_input_allows_a_maximum_length_unicode_answer() {
    let vectors = vectors();
    let mut body: serde_json::Value =
        serde_json::from_str(&text(&vectors["envelope"], "canonical")).unwrap();
    body["payload"] = json!({"text": "🙏".repeat(4_000)});
    let escaped = body.to_string().replace('🙏', "\\ud83d\\ude4f");
    assert!(prepare_envelope(
        escaped,
        "laptop".into(),
        text(&vectors["device"], "publicKey")
    )
    .is_ok());
    rejects(format!("{}{}", " ".repeat(65_537), body));
}

#[test]
fn the_signer_is_an_id_and_key_errors_do_not_echo_input() {
    let vectors = vectors();
    let body = text(&vectors["envelope"], "canonical");
    for signer in ["", "../signer", "SIGNER"] {
        assert!(matches!(
            prepare_envelope(
                body.clone(),
                signer.into(),
                text(&vectors["device"], "publicKey")
            ),
            Err(ProtocolError::InvalidSigner)
        ));
    }
    let result = prepare_envelope(body, "laptop".into(), "invalid-key-input".into());
    assert!(matches!(result, Err(ProtocolError::InvalidPublicKey)));
}
