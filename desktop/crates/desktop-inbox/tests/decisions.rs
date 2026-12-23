mod support;

use agency_proto::{EnvelopeId, Id, PublicKey};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use desktop_decide::{Confirmation, Deciding, Draft, Outcome, SendKind, Signer, Stage};
use desktop_inbox::{Decisions, Detail, Inbox, ItemKey};
use p256::ecdsa::signature::hazmat::PrehashSigner;
use p256::ecdsa::{Signature, SigningKey};
use serde_json::{Value, json};
use support::*;

/// The box of `key`, or a failed assertion when there is none.
fn boxed<'a>(decisions: &'a Decisions, key: &ItemKey) -> &'a Deciding {
    let found = decisions.get(key);
    assert!(found.is_some());
    found.unwrap()
}

fn explained(text: &str) -> Value {
    json!({"parts": [{"type": "source", "text": text}]})
}

/// One request with options, whose explanation is `text`.
fn inbox_of(text: &str) -> Inbox {
    let mut team = team("acme", "app", "Title", vec![]);
    let request = overlay(
        &team["view"]["requests"][0],
        json!({
            "options": [
                {"key": "a", "text": "Yes", "isRecommended": false},
                {"key": "b", "text": "No", "isRecommended": false},
            ],
            "explanation": explained(text),
        }),
    );
    team["view"]["requests"] = json!([request]);
    loaded(vec![team])
}

fn empty_inbox() -> Inbox {
    let mut team = team("acme", "app", "Title", vec![]);
    team["view"]["requests"] = json!([]);
    team["mine"] = json!([]);
    loaded(vec![team])
}

fn key_of(inbox: &Inbox) -> ItemKey {
    inbox.visible().unwrap()[0].key.clone()
}

fn opened(decisions: &Decisions, inbox: &Inbox) -> (Decisions, ItemKey) {
    let key = key_of(inbox);
    let Some(Detail::Request(detail)) = inbox.data().unwrap().detail(&key) else {
        panic!("not a request");
    };
    (decisions.opened(&key, detail.decidable().unwrap()), key)
}

fn written(text: &str) -> Draft {
    Draft {
        choice: Some("a".to_owned()),
        text: text.to_owned(),
    }
}

fn signing_key() -> SigningKey {
    SigningKey::from_slice(&[9; 32]).unwrap()
}

fn signer() -> Signer {
    let point = signing_key().verifying_key().to_sec1_point(false);
    let key = PublicKey::try_from(format!("p256:{}", STANDARD.encode(point.as_bytes()))).unwrap();
    Signer {
        account: Id::parse("alice").unwrap(),
        device: key.device_id(),
        key,
    }
}

fn envelope_id() -> (EnvelopeId, String) {
    (
        EnvelopeId::from_bytes([1; 16]),
        "2026-11-24T12:00:00Z".to_owned(),
    )
}

/// The box of `key` sent as far as the provider's answer, which `signing_key` gives.
fn signed(decisions: &Decisions, key: &ItemKey) -> Decisions {
    let sent = decisions.step(key, |deciding| {
        deciding.edit(written("go")).send(
            SendKind::Decide,
            Confirmation::Skip,
            &signer(),
            envelope_id(),
        )
    });
    let mut request = None;
    let asked = sent.step(key, |deciding| {
        let (deciding, asked) = deciding.ask_presence();
        request = asked;
        deciding
    });
    let signature: Signature = signing_key()
        .sign_prehash(&request.expect("a prepared decision asks once").digest)
        .unwrap();
    asked.step(key, |deciding| {
        deciding.answered(Outcome::Signed(signature.to_bytes().to_vec()))
    })
}

#[test]
fn an_opened_request_has_a_box_with_nothing_written() {
    let inbox = inbox_of("one");
    let (decisions, key) = opened(&Decisions::default(), &inbox);
    let deciding = boxed(&decisions, &key);
    assert_eq!(deciding.stage(), &Stage::Reviewing { notice: None });
    assert_eq!(deciding.draft(), &Draft::default());
}

#[test]
fn what_was_written_is_kept_through_a_read_of_the_same_request() {
    let inbox = inbox_of("one");
    let (decisions, key) = opened(&Decisions::default(), &inbox);
    let decisions = decisions.step(&key, |deciding| deciding.edit(written("hello")));
    let after = decisions.after_read(inbox_of("one").data().unwrap());
    let deciding = boxed(&after, &key);
    assert_eq!(deciding.draft(), &written("hello"));
    assert_eq!(deciding.stage(), &Stage::Reviewing { notice: None });
}

#[test]
fn a_rewritten_explanation_holds_the_box_and_keeps_what_was_written() {
    let (decisions, key) = opened(&Decisions::default(), &inbox_of("one"));
    let decisions = decisions.step(&key, |deciding| deciding.edit(written("hello")));
    let after = decisions.after_read(inbox_of("two").data().unwrap());
    let deciding = boxed(&after, &key);
    assert_eq!(deciding.stage(), &Stage::Held);
    assert_eq!(deciding.draft(), &written("hello"));
}

#[test]
fn opening_a_held_request_again_shows_the_new_explanation_and_keeps_what_was_written() {
    let (decisions, key) = opened(&Decisions::default(), &inbox_of("one"));
    let decisions = decisions.step(&key, |deciding| deciding.edit(written("hello")));
    let held = decisions.after_read(inbox_of("two").data().unwrap());
    let (again, _) = opened(&held, &inbox_of("two"));
    let deciding = boxed(&again, &key);
    assert_eq!(deciding.stage(), &Stage::Reviewing { notice: None });
    assert_eq!(deciding.draft(), &written("hello"));
}

#[test]
fn opening_a_request_in_the_middle_of_a_send_does_not_lose_the_send() {
    let inbox = inbox_of("one");
    let (decisions, key) = opened(&Decisions::default(), &inbox);
    let in_flight = signed(&decisions, &key);
    assert!(matches!(boxed(&in_flight, &key).stage(), Stage::Signed(_)));
    let (again, _) = opened(&in_flight, &inbox);
    assert!(matches!(boxed(&again, &key).stage(), Stage::Signed(_)));
}

#[test]
fn a_box_whose_request_is_no_longer_listed_is_dropped() {
    let (decisions, key) = opened(&Decisions::default(), &inbox_of("one"));
    let after = decisions.after_read(empty_inbox().data().unwrap());
    assert!(after.get(&key).is_none());
}

#[test]
fn a_decision_signed_before_its_request_went_goes_on() {
    let (decisions, key) = opened(&Decisions::default(), &inbox_of("one"));
    let in_flight = signed(&decisions, &key);
    let after = in_flight.after_read(empty_inbox().data().unwrap());
    assert!(matches!(boxed(&after, &key).stage(), Stage::Signed(_)));
}

#[test]
fn only_a_signed_decision_goes_on_to_the_next_inbox_and_as_a_kept_one() {
    let (decisions, key) = opened(&Decisions::default(), &inbox_of("one"));
    let written_only = decisions.step(&key, |deciding| deciding.edit(written("hello")));
    assert!(written_only.unresolved().get(&key).is_none());
    let in_flight = signed(&decisions, &key);
    let Stage::Signed(document) = boxed(&in_flight, &key).stage().clone() else {
        panic!("not signed");
    };
    let posting = in_flight.step(&key, |deciding| deciding.sending().0);
    for unanswered in [&in_flight, &posting, &posting.unresolved()] {
        let next = unanswered.unresolved();
        assert_eq!(boxed(&next, &key).stage(), &Stage::Kept(document.clone()));
    }
    let sent = posting.step(&key, |deciding| deciding.sent(Ok(())));
    assert!(sent.unresolved().get(&key).is_none());
}

#[test]
fn a_kept_decision_stays_when_its_request_is_no_longer_listed() {
    let (decisions, key) = opened(&Decisions::default(), &inbox_of("one"));
    let kept = signed(&decisions, &key).unresolved();
    let after = kept.after_read(empty_inbox().data().unwrap());
    assert!(matches!(boxed(&after, &key).stage(), Stage::Kept(_)));
    let (again, _) = opened(&after, &inbox_of("two"));
    assert!(matches!(boxed(&again, &key).stage(), Stage::Kept(_)));
}

#[test]
fn a_step_of_a_request_without_a_box_changes_nothing() {
    let inbox = inbox_of("one");
    let decisions =
        Decisions::default().step(&key_of(&inbox), |deciding| deciding.edit(written("hello")));
    assert!(decisions.get(&key_of(&inbox)).is_none());
}

#[test]
fn a_sent_decision_stays_while_its_request_is_listed_and_goes_when_it_is_not() {
    let inbox = inbox_of("one");
    let (decisions, key) = opened(&Decisions::default(), &inbox);
    let sent = signed(&decisions, &key)
        .step(&key, |deciding| deciding.sending().0)
        .step(&key, |deciding| deciding.sent(Ok(())));
    assert!(matches!(boxed(&sent, &key).stage(), Stage::Sent { .. }));
    let listed = sent.after_read(inbox.data().unwrap());
    assert!(matches!(boxed(&listed, &key).stage(), Stage::Sent { .. }));
    assert!(
        listed
            .after_read(empty_inbox().data().unwrap())
            .get(&key)
            .is_none()
    );
}
