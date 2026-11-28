//! A member's message to an agent: its signed kind, and the texts every node and the harness take or refuse
//! (`testdata/conversation-text.json`).
use agency_proto::message::{is_conversation_text, MAX_TEXT};
use agency_proto::{AccountKey, Kind, Signed};
mod common;
use common::*;

fn sample() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/conversation-text.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn every_text_the_sample_takes_is_taken() {
    let sample = sample();
    for text in sample["taken"].as_array().unwrap() {
        let text = text.as_str().unwrap();
        assert!(is_conversation_text(text, MAX_TEXT), "{text:?}");
        let mut written = message();
        written.text = text.into();
        assert_eq!(written.validate(), Ok(()), "{text:?}");
    }
}

#[test]
fn every_text_the_sample_refuses_is_refused() {
    let sample = sample();
    let refused = sample["refused"].as_array().unwrap();
    assert!(refused.len() > 20);
    for case in refused {
        let text = case["text"].as_str().unwrap();
        let mut written = message();
        written.text = text.into();
        assert!(written.validate().is_err(), "{}", case["why"]);
    }
}

#[test]
fn the_sample_names_the_limit_the_code_has() {
    assert_eq!(sample()["maxCharacters"], MAX_TEXT);
}

#[test]
fn a_message_signature_is_no_envelope_signature() {
    let device = AccountKey::from_seed([9u8; 32]);
    let signed = Signed::sign(Kind::Message, message(), id("laptop"), &device).unwrap();
    assert!(signed.verify(Kind::Message, &device.public()));
    assert!(!signed.verify(Kind::Envelope, &device.public()));
    let as_envelope = Signed::sign(Kind::Envelope, message(), id("laptop"), &device).unwrap();
    assert!(!as_envelope.verify(Kind::Message, &device.public()));
}

#[test]
fn a_message_signed_by_another_key_does_not_verify() {
    let device = AccountKey::from_seed([9u8; 32]);
    let other = AccountKey::from_seed([11u8; 32]);
    let signed = Signed::sign(Kind::Message, message(), id("laptop"), &other).unwrap();
    assert!(!signed.verify(Kind::Message, &device.public()));
}

#[test]
fn a_message_reads_back_as_it_was_written() {
    let written = message_with_reply();
    let wire = serde_json::to_value(&written).unwrap();
    assert_eq!(wire["inReplyTo"], "r-7f3a");
    assert!(serde_json::to_value(message())
        .unwrap()
        .get("inReplyTo")
        .is_none());
    let read: agency_proto::Message = serde_json::from_value(wire).unwrap();
    assert_eq!(read, written);
}
