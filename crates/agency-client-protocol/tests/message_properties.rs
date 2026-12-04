mod common;

use agency_client_protocol::{prepare_message, ProtocolError};
use common::{text, vectors};
use serde_json::{json, Value};

// Fixed generator seed makes every failing input reproducible; boundary cases live in message.rs.
fn words(mut seed: u32, length: usize) -> String {
    (0..length)
        .filter_map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            char::from_u32(seed % 0x110000)
        })
        .collect()
}

#[test]
fn generated_unicode_is_preserved_or_refused_never_silently_cleaned() {
    let vectors = vectors();
    let vector = &vectors["message"];
    let original: Value = serde_json::from_str(&text(vector, "canonical")).unwrap();
    let key = text(&vectors["device"], "publicKey");
    for seed in 1..=256 {
        let input = format!(
            "a{}\n\t{}",
            words(seed, seed as usize),
            words(seed + 999, 5)
        );
        let mut body = original.clone();
        body["text"] = json!(input);
        let result = prepare_message(body.to_string(), text(vector, "signer"), key.clone());
        if agency_proto::message::is_conversation_text(&input, 4000) {
            let prepared = result.unwrap();
            let bytes = prepared.signing_text();
            let signed_text = std::str::from_utf8(&bytes).unwrap();
            let actual: Value =
                serde_json::from_str(signed_text.strip_prefix("agency/v1/message\n").unwrap())
                    .unwrap();
            assert_eq!(actual, body);
            assert_eq!(
                prepared.completed(text(vector, "signature")),
                Err(ProtocolError::InvalidSignature)
            );
            let pretty = serde_json::to_string_pretty(&body).unwrap();
            let escaped = pretty.replace("\"text\":", "\"\\u0074ext\":");
            let equivalent = prepare_message(escaped, text(vector, "signer"), key.clone()).unwrap();
            assert_eq!(equivalent.signing_text(), bytes);
        } else {
            assert!(matches!(result, Err(ProtocolError::InvalidMessage)));
        }
    }
}

#[test]
fn every_ascii_control_except_tab_and_line_feed_is_refused_in_text() {
    let vectors = vectors();
    let original: Value = serde_json::from_str(&text(&vectors["message"], "canonical")).unwrap();
    for control in (0..32).chain(std::iter::once(127)) {
        let mut body = original.clone();
        body["text"] = json!(format!("a{}b", char::from_u32(control).unwrap()));
        let result = prepare_message(
            body.to_string(),
            "laptop".into(),
            text(&vectors["device"], "publicKey"),
        );
        assert_eq!(result.is_ok(), matches!(control, 9 | 10));
    }
}
