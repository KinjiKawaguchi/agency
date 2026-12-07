mod support;

use agency_proto::{EnvelopeKind, Id};
use desktop_inbox::{Detail, Inbox};
use serde_json::{Value, json};
use support::*;

fn inbox_with(fields: Value) -> Inbox {
    let mut team = team("acme", "app", "Title", vec![]);
    let request = overlay(&team["view"]["requests"][0], fields);
    team["view"]["requests"] = json!([request]);
    loaded(vec![team])
}

fn decidable_of(inbox: &Inbox) -> Option<desktop_decide::Decidable> {
    let key = &inbox.visible().unwrap()[0].key;
    match inbox.data().unwrap().detail(key) {
        Some(Detail::Request(detail)) => detail.decidable(),
        other => panic!("not a request: {other:?}"),
    }
}

#[test]
fn an_open_request_is_decided_where_it_is_answered() {
    let decidable = decidable_of(&inbox_with(json!({
        "options": [
            {"key": "a", "text": "Yes", "isRecommended": true},
            {"key": "b", "text": "No", "isRecommended": false},
        ],
    })))
    .unwrap();
    assert_eq!(decidable.org, Id::parse("acme").unwrap());
    assert_eq!(decidable.team, Id::parse("app").unwrap());
    assert_eq!(decidable.answer_with.kind, EnvelopeKind::Answer);
    assert_eq!(decidable.answer_with.target, "r-1");
    assert_eq!(decidable.option_keys, ["a", "b"]);
}

#[test]
fn a_judgement_is_decided_too() {
    let decidable = decidable_of(&inbox_with(json!({
        "answerWith": {"kind": "judge", "target": "app#12"},
    })))
    .unwrap();
    assert_eq!(decidable.answer_with.kind, EnvelopeKind::Judge);
    assert_eq!(decidable.answer_with.target, "app#12");
}

#[test]
fn an_envelope_the_inbox_never_sends_is_not_decided_here() {
    for kind in ["prioritize", "createTicket", "message", ""] {
        let inbox = inbox_with(json!({"answerWith": {"kind": kind, "target": "x"}}));
        assert_eq!(decidable_of(&inbox), None, "{kind:?}");
    }
}

#[test]
fn a_rewritten_explanation_is_another_one_and_a_read_of_the_same_is_not() {
    let explanation =
        |text: &str| json!({"explanation": {"parts": [{"type": "source", "text": text}]}});
    let key = |fields: Value| decidable_of(&inbox_with(fields)).unwrap().explanation;
    assert_eq!(key(explanation("one")), key(explanation("one")));
    assert_ne!(key(explanation("one")), key(explanation("two")));
    assert_ne!(
        key(explanation("one")),
        key(json!({})),
        "one that went is a change"
    );
}
