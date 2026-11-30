//! `intent` in the payload of an answer: what a comment says it is, and what keeps an envelope signed before it
//! the same bytes.
mod common;

use agency_proto::canonical::canonical_of;
use agency_proto::{AnswerIntent, Envelope, EnvelopeKind, Payload};
use common::{comment_envelope, question_envelope};

fn with_payload(mut envelope: Envelope, payload: Payload) -> Envelope {
    envelope.payload = payload;
    envelope
}

#[test]
fn an_envelope_without_an_intent_is_the_bytes_it_was_before() {
    let canonical = canonical_of(&comment_envelope()).unwrap();
    assert!(!canonical.contains("intent"), "{canonical}");
    assert!(canonical.contains(r#""payload":{"text":"#));
}

#[test]
fn a_question_says_so_in_its_signed_payload() {
    let envelope = question_envelope();
    assert_eq!(envelope.validate(), Ok(()));
    let canonical = canonical_of(&envelope).unwrap();
    assert!(canonical.contains(r#""intent":"question""#), "{canonical}");
    let back: Envelope = serde_json::from_str(&canonical).unwrap();
    assert_eq!(back, envelope);
}

#[test]
fn an_intent_belongs_to_an_answer_with_words_and_no_choice() {
    let comment = |text: &str, choice: Option<&str>| Payload {
        text: text.into(),
        choice: choice.map(Into::into),
        intent: Some(AnswerIntent::Comment),
    };
    let base = comment_envelope();
    assert_eq!(
        with_payload(base.clone(), comment("why", None)).validate(),
        Ok(())
    );
    for (what, payload) in [
        ("a choice", comment("why", Some("a"))),
        ("a choice and no words", comment("", Some("a"))),
    ] {
        let error = with_payload(base.clone(), payload).validate().unwrap_err();
        assert_eq!(error, "malformed intent", "{what}");
    }
    let judged = Envelope {
        kind: EnvelopeKind::Judge,
        ..with_payload(base.clone(), comment("why", None))
    };
    assert_eq!(judged.validate(), Err("malformed intent".into()));
    let prioritized = Envelope {
        kind: EnvelopeKind::Prioritize,
        payload: Payload {
            text: String::new(),
            choice: Some("high".into()),
            intent: Some(AnswerIntent::Comment),
        },
        ..base
    };
    assert_eq!(prioritized.validate(), Err("malformed priority".into()));
}

#[test]
fn a_word_for_an_intent_the_release_does_not_know_is_refused() {
    let text = r#"{"text":"x","intent":"shout"}"#;
    assert!(serde_json::from_str::<Payload>(text).is_err());
}
