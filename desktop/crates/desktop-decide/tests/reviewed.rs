//! P4, P5 and P9 of #2138: what is signed is what was reviewed, bound to the explanation the person read; the digest is
//! one SHA-256 of the protocol's signed text; and a comment never decides.
mod support;

use agency_proto::{Envelope, EnvelopeId, EnvelopeKind, Kind, Payload, Signed};
use desktop_decide::{
    Confirmation, Deciding, Draft, NotPrepared, Notice, Provider, SendKind, Stage, prepare,
};
use proptest::prelude::*;
use sha2::{Digest, Sha256};
use support::{AT, Answer, RecordingProvider, decidable, draft, envelope_id, id, signer};

const KEY: u8 = 9;
const OPTIONS: [&str; 2] = ["ship", "wait"];

/// The envelope the person reviewed, written out from what they saw: the request's place, their words, and the
/// option only when they decided.
fn reviewed(written: &Draft, send: SendKind) -> Envelope {
    Envelope {
        id: EnvelopeId::from_bytes([1; 16]),
        kind: EnvelopeKind::Answer,
        org: id("acme"),
        team: id("app"),
        target: "r-1".to_owned(),
        payload: Payload {
            text: written.text.trim().to_owned(),
            choice: (send == SendKind::Decide)
                .then(|| written.choice.clone())
                .flatten(),
                seen: None,
        },
        account: id("alice"),
        at: AT.to_owned(),
    }
}

fn digest_of_reviewed(written: &Draft, send: SendKind) -> [u8; 32] {
    let text = Signed::<Envelope>::signing_text(Kind::Envelope, &reviewed(written, send)).unwrap();
    Sha256::digest(text).into()
}

fn drafts() -> impl Strategy<Value = Draft> {
    (
        prop::option::of(prop::sample::select(OPTIONS.to_vec())),
        "[a-zA-Z0-9 \\.\\?\u{3042}-\u{3093}\u{1F600}\"\\\\\n]{1,80}",
    )
        .prop_filter("words, which a comment needs", |(_, text)| {
            !text.trim().is_empty()
        })
        .prop_map(|(choice, text)| draft(choice, &text))
}

fn sends() -> impl Strategy<Value = SendKind> {
    prop_oneof![Just(SendKind::Decide), Just(SendKind::Comment)]
}

/// Sends `written` and gives the one request to the provider and its answer back.
fn signed(written: &Draft, send: SendKind, provider: &mut RecordingProvider) -> Deciding {
    let deciding = Deciding::new(decidable(&OPTIONS, "first"), written.clone()).send(
        send,
        Confirmation::Skip,
        &signer(KEY),
        envelope_id(1),
    );
    let (deciding, request) = deciding.ask_presence();
    let outcome = provider.sign(&request.expect("a prepared decision"));
    deciding.answered(outcome)
}

proptest! {
    /// The provider gets the digest of the reviewed envelope's signed text, and the document is that envelope.
    #[test]
    fn the_provider_signs_the_reviewed_envelope(written in drafts(), send in sends()) {
        prop_assume!(send == SendKind::Comment || written.choice.is_some());
        let mut provider = RecordingProvider::new(KEY, Answer::Low);
        let deciding = signed(&written, send, &mut provider);
        prop_assert_eq!(provider.requests.len(), 1);
        prop_assert_eq!(provider.requests[0].digest, digest_of_reviewed(&written, send));
        let Stage::Signed(document) = deciding.stage() else {
            return Err(TestCaseError::fail(format!("no document: {:?}", deciding.stage())));
        };
        prop_assert_eq!(&document.body, &reviewed(&written, send));
        prop_assert!(document.verify(Kind::Envelope, &signer(KEY).key));
    }

    /// The digest is the SHA-256 of the protocol's signed text, taken once.
    #[test]
    fn the_digest_is_one_sha256_of_the_signed_text(written in drafts()) {
        let prepared = prepare(
            &decidable(&OPTIONS, "first"),
            &written,
            SendKind::Comment,
            &signer(KEY),
            envelope_id(1),
        )
        .unwrap();
        let text = Signed::<Envelope>::signing_text(Kind::Envelope, prepared.envelope()).unwrap();
        prop_assert_eq!(prepared.signing_text(), &text[..]);
        let (_, request) = Deciding::new(decidable(&OPTIONS, "first"), written)
            .send(SendKind::Comment, Confirmation::Skip, &signer(KEY), envelope_id(1))
            .ask_presence();
        let once: [u8; 32] = Sha256::digest(&text).into();
        prop_assert_eq!(request.unwrap().digest, once);
    }

    /// A comment carries no option, whatever the box has picked, so it never decides.
    #[test]
    fn a_comment_never_carries_an_option(written in drafts()) {
        let mut provider = RecordingProvider::new(KEY, Answer::Low);
        let deciding = signed(&written, SendKind::Comment, &mut provider);
        let Stage::Signed(document) = deciding.stage() else {
            return Err(TestCaseError::fail(format!("no document: {:?}", deciding.stage())));
        };
        prop_assert_eq!(&document.body.payload.choice, &None);
        prop_assert_eq!(document.body.validate(), Ok(()));
    }
}

/// The words signed are the words the confirmation shows: without the blank lines and spaces around them, such as
/// the new line a key that sends leaves in the note.
#[test]
fn the_words_signed_have_no_blank_around_them() {
    let prepared = prepare(
        &decidable(&OPTIONS, "first"),
        &draft(Some("ship"), "\n  Go ahead.\n"),
        SendKind::Decide,
        &signer(KEY),
        envelope_id(1),
    )
    .unwrap();
    assert_eq!(prepared.envelope().payload.text, "Go ahead.");
}

#[test]
fn what_is_written_after_the_send_does_not_change_what_is_signed() {
    let written = draft(Some("ship"), "Go ahead.");
    let mut provider = RecordingProvider::new(KEY, Answer::Low);
    let deciding = Deciding::new(decidable(&OPTIONS, "first"), written.clone())
        .send(
            SendKind::Decide,
            Confirmation::Ask,
            &signer(KEY),
            envelope_id(1),
        )
        .edit(draft(Some("wait"), "Hold on."))
        .confirm()
        .edit(draft(Some("wait"), "Hold on."));
    let (deciding, request) = deciding.ask_presence();
    let outcome = provider.sign(&request.unwrap());
    let _ = deciding.answered(outcome);
    assert_eq!(
        provider.requests[0].digest,
        digest_of_reviewed(&written, SendKind::Decide)
    );
}

#[test]
fn deciding_takes_one_of_the_requests_options() {
    let decide = |options: &[&str], written: Draft| {
        let deciding = Deciding::new(decidable(options, "first"), written);
        deciding.send(
            SendKind::Decide,
            Confirmation::Skip,
            &signer(KEY),
            envelope_id(1),
        )
    };
    let refused = |why| Stage::Reviewing {
        notice: Some(Notice::NotPrepared(why)),
    };
    assert_eq!(
        decide(&OPTIONS, draft(None, "Fine.")).stage(),
        &refused(NotPrepared::NeedOption)
    );
    assert_eq!(
        decide(&OPTIONS, draft(Some("later"), "")).stage(),
        &refused(NotPrepared::UnknownOption)
    );
    assert_eq!(
        decide(&OPTIONS, draft(None, "  ")).stage(),
        &refused(NotPrepared::NeedOption)
    );
    assert_eq!(
        decide(&[], draft(None, "  ")).stage(),
        &refused(NotPrepared::Shape)
    );
    assert!(
        matches!(decide(&[], draft(None, "Yes.")).stage(), Stage::Prepared(_)),
        "an answer without options"
    );

    let mut priority = decidable(&OPTIONS, "first");
    priority.answer_with.kind = EnvelopeKind::Prioritize;
    let deciding = Deciding::new(priority, draft(Some("ship"), "")).send(
        SendKind::Decide,
        Confirmation::Skip,
        &signer(KEY),
        envelope_id(1),
    );
    assert_eq!(deciding.stage(), &refused(NotPrepared::NotADecision));
}

fn open() -> Deciding {
    Deciding::new(
        decidable(&OPTIONS, "first"),
        draft(Some("ship"), "Go ahead."),
    )
}

fn prepared() -> Deciding {
    open().send(
        SendKind::Decide,
        Confirmation::Skip,
        &signer(KEY),
        envelope_id(1),
    )
}

fn rewritten() -> Option<desktop_decide::Decidable> {
    Some(decidable(&OPTIONS, "second"))
}

#[test]
fn a_rewritten_explanation_before_the_check_drops_the_prepared_decision() {
    for before in [
        prepared(),
        open().send(
            SendKind::Decide,
            Confirmation::Ask,
            &signer(KEY),
            envelope_id(1),
        ),
        open(),
    ] {
        let held = before.read(rewritten());
        assert_eq!(held.stage(), &Stage::Held);
        let (held, request) = held.ask_presence();
        assert_eq!(request, None, "nothing is asked of the key while held");
        let held = held.send(
            SendKind::Decide,
            Confirmation::Skip,
            &signer(KEY),
            envelope_id(2),
        );
        assert_eq!(held.stage(), &Stage::Held, "nor sent");

        let read = held.read_explanation();
        let again = read.send(
            SendKind::Decide,
            Confirmation::Skip,
            &signer(KEY),
            envelope_id(2),
        );
        assert!(
            matches!(again.stage(), Stage::Confirming(_)),
            "after reading a changed explanation the send is confirmed: {:?}",
            again.stage()
        );
        assert!(
            confirmed_and_signed(again),
            "a decision on the explanation read is made"
        );
    }
}

#[test]
fn a_rewritten_explanation_during_the_check_sends_nothing_even_when_signed() {
    let mut provider = RecordingProvider::new(KEY, Answer::Low);
    let (deciding, request) = prepared().ask_presence();
    let deciding = deciding.read(rewritten());
    let outcome = provider.sign(&request.unwrap());
    let deciding = deciding.answered(outcome);
    assert_eq!(deciding.stage(), &Stage::Held);
    assert_eq!(deciding.sending().1, None);
}

#[test]
fn a_request_gone_during_the_check_sends_nothing() {
    let mut provider = RecordingProvider::new(KEY, Answer::Low);
    let (deciding, request) = prepared().ask_presence();
    let deciding = deciding.read(None);
    let outcome = provider.sign(&request.unwrap());
    let deciding = deciding.answered(outcome);
    assert_eq!(deciding.stage(), &Stage::Gone);
    assert_eq!(deciding.sending().1, None);
}

#[test]
fn a_signed_decision_goes_on_whatever_is_read_after_it() {
    let mut provider = RecordingProvider::new(KEY, Answer::Low);
    let (deciding, request) = prepared().ask_presence();
    let outcome = provider.sign(&request.unwrap());
    let deciding = deciding.answered(outcome).read(rewritten()).read(None);
    assert!(
        deciding.sending().1.is_some(),
        "what the person checked is sent"
    );
}

#[test]
fn a_send_not_taken_after_a_rewrite_holds_the_box_for_the_new_explanation() {
    let mut provider = RecordingProvider::new(KEY, Answer::Low);
    let (deciding, request) = prepared().ask_presence();
    let outcome = provider.sign(&request.unwrap());
    let (deciding, document) = deciding.answered(outcome).read(rewritten()).sending();
    assert!(document.is_some(), "what the person checked is sent");
    let deciding = deciding.sent(Err(desktop_decide::SendFailure::Refused));
    assert_eq!(
        deciding.stage(),
        &Stage::Held,
        "the next send waits for the new explanation to be read"
    );
    assert_eq!(deciding.draft(), &draft(Some("ship"), "Go ahead."));

    let again = deciding.read_explanation().send(
        SendKind::Decide,
        Confirmation::Skip,
        &signer(KEY),
        envelope_id(2),
    );
    assert!(
        matches!(again.stage(), Stage::Confirming(_)),
        "confirmed after reading the new explanation: {:?}",
        again.stage()
    );
    assert!(confirmed_and_signed(again));
}

/// Confirms, asks the provider and gives its signature: whether that made a document.
fn confirmed_and_signed(deciding: Deciding) -> bool {
    let mut provider = RecordingProvider::new(KEY, Answer::Low);
    let (deciding, request) = deciding.confirm().ask_presence();
    let Some(request) = request else {
        return false;
    };
    let outcome = provider.sign(&request);
    matches!(deciding.answered(outcome).stage(), Stage::Signed(_))
}

#[test]
fn a_second_read_of_the_same_rewrite_keeps_the_box_held() {
    let held = open().read(rewritten());
    assert_eq!(held.stage(), &Stage::Held);
    let polled = held.read(rewritten());
    assert_eq!(
        polled.stage(),
        &Stage::Held,
        "an ordinary poll does not reopen the box"
    );
    let (polled, request) = polled
        .send(
            SendKind::Decide,
            Confirmation::Skip,
            &signer(KEY),
            envelope_id(2),
        )
        .ask_presence();
    assert_eq!(
        request, None,
        "nothing is signed on the explanation not read"
    );
    assert_eq!(polled.stage(), &Stage::Held);

    let back = polled.read(Some(decidable(&OPTIONS, "first")));
    assert_eq!(
        back.stage(),
        &Stage::Reviewing { notice: None },
        "the one read is back"
    );
}

#[test]
fn the_request_names_the_prepared_key_and_only_that_key_completes() {
    let (deciding, request) = prepared().ask_presence();
    let request = request.unwrap();
    assert_eq!(
        request.key,
        signer(KEY).key,
        "the provider is told which key"
    );
    let Stage::AwaitingPresence { prepared, .. } = deciding.stage() else {
        panic!("{:?}", deciding.stage());
    };
    assert_eq!(prepared.signer(), &signer(KEY));

    let mut another = RecordingProvider::new(KEY + 1, Answer::Low);
    let outcome = another.sign(&request);
    assert_eq!(
        deciding.clone().answered(outcome).stage(),
        &Stage::Reviewing {
            notice: Some(Notice::NoDocument(
                desktop_decide::NoDocument::DoesNotVerify
            ))
        },
        "another device's signature makes no document"
    );
    let mut own = RecordingProvider::new(KEY, Answer::Low);
    let outcome = own.sign(&request);
    let Stage::Signed(document) = deciding.answered(outcome).stage().clone() else {
        panic!("the prepared key's signature completes");
    };
    assert_eq!(document.signer, signer(KEY).device);
}
