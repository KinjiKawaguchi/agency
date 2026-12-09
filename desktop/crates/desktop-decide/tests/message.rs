//! A message to an agent: made once from what the person opened and wrote, signed as the protocol's own bytes under the
//! kind line of a message, and a document only from a signature that verifies with the key of the device it names.
mod support;

use agency_proto::conversation_answers::SignedMessageInput;
use agency_proto::{EnvelopeId, Kind, Message, Signed};
use desktop_decide::{
    MessageTarget, NoDocument, NotPrepared, Outcome, PreparedMessage, Provider, Signer,
    complete_message, message_body, prepare_message,
};
use proptest::prelude::*;
use sha2::{Digest, Sha256};
use support::{AT, Answer, RecordingProvider, id, low, signer, signing_key};

fn target(team: &str, talk_with: &str) -> MessageTarget {
    MessageTarget {
        org: id("acme"),
        team: id(team),
        talk_with: talk_with.to_owned(),
    }
}

fn message_id(byte: u8) -> (EnvelopeId, String) {
    (EnvelopeId::from_bytes([byte; 16]), AT.to_owned())
}

fn prepared(text: &str) -> PreparedMessage {
    prepare_message(&target("app", "lead"), text, &signer(9), message_id(1)).unwrap()
}

#[test]
fn the_message_names_what_the_person_opened_and_who_they_are() {
    let someone = Signer {
        account: id("bob"),
        ..signer(9)
    };
    let target = MessageTarget {
        org: id("globex"),
        team: id("web"),
        talk_with: "designer".into(),
    };
    let prepared = prepare_message(&target, "Where are we?", &someone, message_id(1)).unwrap();
    let message = prepared.message();
    assert_eq!(message.org, id("globex"));
    assert_eq!(message.team, id("web"));
    assert_eq!(message.to, "designer");
    assert_eq!(message.account, id("bob"));
    assert_eq!(message.in_reply_to, None);
}

#[test]
fn the_text_is_kept_with_its_spaces_and_lines() {
    let prepared = prepared("  first\n\tsecond  ");
    assert_eq!(prepared.message().text, "  first\n\tsecond  ");
}

proptest! {
    #[test]
    fn a_message_is_for_the_place_it_began_on_and_the_account_signed_in(
        team in prop::sample::select(vec!["app", "web"]),
        talk_with in prop::sample::select(vec!["lead", "designer"]),
        key in 1u8..4,
    ) {
        let prepared = prepare_message(&target(team, talk_with), "hello", &signer(key), message_id(1)).unwrap();
        let message = prepared.message();
        prop_assert_eq!(&message.team, &id(team));
        prop_assert_eq!(message.to.as_str(), talk_with);
        prop_assert_eq!(&message.org, &id("acme"));
        prop_assert_eq!(&message.account, &signer(key).account);
    }

    #[test]
    fn the_text_is_the_words_written_to_the_byte(text in "[a-z \n\t日本語]{1,60}") {
        prop_assume!(!text.trim().is_empty());
        let prepared = prepare_message(&target("app", "lead"), &text, &signer(9), message_id(1)).unwrap();
        prop_assert_eq!(prepared.message().text.as_str(), text.as_str());
    }

    #[test]
    fn the_id_and_the_time_of_the_body_are_the_ones_the_send_asked_with(byte in any::<u8>(), second in 0u32..60) {
        let at = format!("2026-11-24T12:00:{second:02}Z");
        let prepared = prepare_message(
            &target("app", "lead"), "hello", &signer(9),
            (EnvelopeId::from_bytes([byte; 16]), at.clone()),
        ).unwrap();
        prop_assert_eq!(&prepared.message().id, &EnvelopeId::from_bytes([byte; 16]));
        prop_assert_eq!(&prepared.message().at, &at);
        let signed = complete_message(prepared, Outcome::Signed(signature(9, &message_text(byte, &at)))).unwrap();
        prop_assert_eq!(&signed.body.id, &EnvelopeId::from_bytes([byte; 16]));
        prop_assert_eq!(&signed.body.at, &at);
    }
}

fn message_text(byte: u8, at: &str) -> Vec<u8> {
    let prepared = prepare_message(
        &target("app", "lead"),
        "hello",
        &signer(9),
        (EnvelopeId::from_bytes([byte; 16]), at.to_owned()),
    )
    .unwrap();
    prepared.signing_text().to_vec()
}

fn signature(key: u8, text: &[u8]) -> Vec<u8> {
    low(&signing_key(key), &Sha256::digest(text).into()).to_vec()
}

#[test]
fn a_text_the_protocol_refuses_or_an_agent_it_does_not_name_is_not_prepared() {
    for text in ["", " \n ", "a\u{1b}[31m", "a\u{202e}b", &"あ".repeat(4001)] {
        assert_eq!(
            prepare_message(&target("app", "lead"), text, &signer(9), message_id(1)).err(),
            Some(NotPrepared::Shape),
            "{text:?}"
        );
    }
    for talk_with in ["", "a b", "a/b", "../x", "a#b"] {
        assert_eq!(
            prepare_message(
                &target("app", talk_with),
                "hello",
                &signer(9),
                message_id(1)
            )
            .err(),
            Some(NotPrepared::Shape),
            "{talk_with:?}"
        );
    }
}

#[test]
fn the_signing_text_is_the_protocols_text_of_a_message_and_not_of_a_decision() {
    let prepared = prepared("hello");
    let message: &Message = prepared.message();
    assert_eq!(
        prepared.signing_text(),
        Signed::<Message>::signing_text(Kind::Message, message)
            .unwrap()
            .as_slice()
    );
    assert_ne!(
        prepared.signing_text(),
        Signed::<Message>::signing_text(Kind::Envelope, message)
            .unwrap()
            .as_slice()
    );
}

#[test]
fn the_provider_is_asked_for_the_key_of_the_device_and_the_digest_of_the_text_once() {
    let prepared = prepared("hello");
    let request = prepared.sign_request();
    assert_eq!(request.key, prepared.signer().key);
    assert_eq!(request.key, signer(9).key);
    assert_eq!(
        request.digest,
        <[u8; 32]>::from(Sha256::digest(prepared.signing_text()))
    );
    assert!(!request.silent);
}

#[test]
fn a_signature_that_verifies_gives_the_document_of_the_device_that_was_asked() {
    let prepared = prepared("hello");
    let mut provider = RecordingProvider::new(9, Answer::Low);
    let outcome = provider.sign(&prepared.sign_request());
    let signer = prepared.signer().clone();
    let signed = complete_message(prepared, outcome).unwrap();
    assert_eq!(signed.signer, signer.device);
    assert_eq!(signer.device, signer.key.device_id());
    assert!(signed.verify(Kind::Message, &signer.key));
    assert!(
        !signed.verify(Kind::Envelope, &signer.key),
        "no decision's kind line"
    );
    assert_eq!(provider.requests.len(), 1);
}

#[test]
fn a_signature_of_another_device_of_another_kind_or_of_other_words_gives_no_document() {
    let ask = || prepared("hello");
    let text = ask().signing_text().to_vec();
    let other_key = complete_message(ask(), Outcome::Signed(signature(8, &text)));
    assert_eq!(other_key.err(), Some(NoDocument::DoesNotVerify));
    let decision_text = Signed::<Message>::signing_text(Kind::Envelope, ask().message()).unwrap();
    let other_kind = complete_message(ask(), Outcome::Signed(signature(9, &decision_text)));
    assert_eq!(other_kind.err(), Some(NoDocument::DoesNotVerify));
    let other_words = prepared("goodbye").signing_text().to_vec();
    let other = complete_message(ask(), Outcome::Signed(signature(9, &other_words)));
    assert_eq!(other.err(), Some(NoDocument::DoesNotVerify));
    let made_up = complete_message(ask(), Outcome::Signed(vec![7; 64]));
    assert_eq!(made_up.err(), Some(NoDocument::DoesNotVerify));
    let short = complete_message(ask(), Outcome::Signed(vec![7; 10]));
    assert_eq!(short.err(), Some(NoDocument::Malformed));
}

#[test]
fn an_answer_that_is_no_signature_gives_no_document() {
    for (outcome, why) in [
        (Outcome::Cancelled, NoDocument::Cancelled),
        (Outcome::SilentContext, NoDocument::SilentContext),
        (Outcome::Failed, NoDocument::ProviderFailed),
        (Outcome::KeyInvalidated, NoDocument::KeyInvalidated),
    ] {
        assert_eq!(
            complete_message(prepared("hello"), outcome).err(),
            Some(why)
        );
    }
}

#[test]
fn the_body_posted_is_the_signed_message_as_the_protocols_input_and_nothing_else() {
    let (_, signed) = signed("hello", 3);
    assert_eq!(
        message_body(signed.clone()),
        serde_json::to_vec(&SignedMessageInput { message: signed }).unwrap()
    );
}

fn signed(text: &str, byte: u8) -> (Vec<u8>, Signed<Message>) {
    let prepared = prepare_message(
        &target("app", "lead"),
        text,
        &signer(9),
        (EnvelopeId::from_bytes([byte; 16]), AT.to_owned()),
    )
    .unwrap();
    let raw = signature(9, prepared.signing_text());
    let signed = complete_message(prepared.clone(), Outcome::Signed(raw)).unwrap();
    (prepared.signing_text().to_vec(), signed)
}

proptest! {
    #[test]
    fn the_posted_bytes_are_the_bytes_signed(text in "[a-z \n\t日本語\"\\\\]{1,60}", byte in any::<u8>()) {
        prop_assume!(!text.trim().is_empty());
        let (signing_text, signed) = signed(&text, byte);
        let body = message_body(signed.clone());
        // Serialized once, as the protocol's own input type: a node reads exactly this.
        prop_assert_eq!(&body, &serde_json::to_vec(&SignedMessageInput { message: signed.clone() }).unwrap());
        let parsed: SignedMessageInput = serde_json::from_slice(&body).unwrap();
        prop_assert_eq!(&parsed.message, &signed);
        // The canonical form of the parsed body is what was signed, and the signature verifies over it.
        let again = Signed::<Message>::signing_text(Kind::Message, &parsed.message.body).unwrap();
        prop_assert_eq!(&again, &signing_text);
        prop_assert!(parsed.message.verify(Kind::Message, &signer(9).key));
    }
}
