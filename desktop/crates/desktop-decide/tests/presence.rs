//! P1, P3 and P3a of #2138: every signature follows one send by the person, asked once and never silently; an
//! answer that is no signature makes no document and is not retried; and what was written is kept.
mod support;

use desktop_decide::{
    Confirmation, Deciding, NoDocument, Notice, Outcome, Provider, SendFailure, SendKind, Stage,
};
use proptest::prelude::*;
use support::{Answer, RecordingProvider, decidable, draft, envelope_id, signer};

const KEY: u8 = 9;

fn open_box() -> Deciding {
    Deciding::new(
        decidable(&["ship", "wait"], "first"),
        draft(Some("ship"), "Go ahead."),
    )
}

fn send(deciding: Deciding, confirmation: Confirmation) -> Deciding {
    deciding.send(SendKind::Decide, confirmation, &signer(KEY), envelope_id(1))
}

/// Asks the provider for the prepared decision, if there is one, and gives its answer.
fn check(deciding: Deciding, provider: &mut RecordingProvider) -> Deciding {
    let (deciding, request) = deciding.ask_presence();
    match request {
        Some(request) => {
            let outcome = provider.sign(&request);
            deciding.answered(outcome)
        }
        None => deciding,
    }
}

fn silent_flags(provider: &RecordingProvider) -> Vec<bool> {
    provider
        .requests
        .iter()
        .map(|request| request.silent)
        .collect()
}

#[test]
fn one_send_asks_the_provider_once_and_never_silently() {
    let mut provider = RecordingProvider::new(KEY, Answer::Low);
    let deciding = check(send(open_box(), Confirmation::Skip), &mut provider);
    assert!(
        matches!(deciding.stage(), Stage::Signed(_)),
        "{:?}",
        deciding.stage()
    );
    assert_eq!(
        silent_flags(&provider),
        vec![false],
        "one request, asking the person"
    );

    let (deciding, again) = deciding.ask_presence();
    assert_eq!(again, None, "a signed decision asks nothing more");
    let deciding = check(deciding, &mut provider);
    assert_eq!(provider.requests.len(), 1, "{:?}", deciding.stage());
}

#[test]
fn a_prepared_decision_gives_its_request_once() {
    let (deciding, first) = send(open_box(), Confirmation::Skip).ask_presence();
    assert!(first.is_some());
    let (_, second) = deciding.ask_presence();
    assert_eq!(
        second, None,
        "awaiting the person's check, nothing more is asked"
    );
}

#[test]
fn the_confirmation_asks_nothing_until_confirmed_and_a_cancel_asks_nothing() {
    let mut provider = RecordingProvider::new(KEY, Answer::Low);
    let confirming = check(send(open_box(), Confirmation::Ask), &mut provider);
    assert!(matches!(confirming.stage(), Stage::Confirming(_)));
    assert_eq!(
        provider.requests.len(),
        0,
        "nothing is signed before the confirmation"
    );

    let cancelled = check(confirming.clone().cancel(), &mut provider);
    assert_eq!(cancelled.stage(), &Stage::Reviewing { notice: None });
    assert_eq!(
        provider.requests.len(),
        0,
        "a cancelled confirmation signs nothing"
    );

    let confirmed = check(confirming.confirm(), &mut provider);
    assert!(matches!(confirmed.stage(), Stage::Signed(_)));
    assert_eq!(provider.requests.len(), 1);
}

fn unsigned() -> [(Outcome, NoDocument); 5] {
    [
        (Outcome::Cancelled, NoDocument::Cancelled),
        (Outcome::SilentContext, NoDocument::SilentContext),
        (Outcome::Failed, NoDocument::ProviderFailed),
        (Outcome::KeyInvalidated, NoDocument::KeyInvalidated),
        (Outcome::Signed(vec![7; 12]), NoDocument::Malformed),
    ]
}

#[test]
fn no_answer_but_a_signature_signs_or_sends_anything_and_none_is_retried() {
    for (outcome, why) in unsigned() {
        let mut provider = RecordingProvider::new(KEY, Answer::Give(outcome));
        let deciding = check(
            check(send(open_box(), Confirmation::Skip), &mut provider),
            &mut provider,
        );
        assert_eq!(
            deciding.stage(),
            &Stage::Reviewing {
                notice: Some(Notice::NoDocument(why))
            }
        );
        assert_eq!(provider.requests.len(), 1, "{why:?} is not retried");
        let (_, document) = deciding.sending();
        assert_eq!(document, None, "{why:?} sends nothing");
    }
}

#[test]
fn a_cancel_or_a_failure_keeps_what_was_written() {
    let written = open_box().draft().clone();
    let cancelled = send(open_box(), Confirmation::Ask).cancel();
    assert_eq!(cancelled.draft(), &written, "a cancelled confirmation");
    for (outcome, why) in unsigned() {
        let mut provider = RecordingProvider::new(KEY, Answer::Give(outcome));
        let deciding = check(send(open_box(), Confirmation::Skip), &mut provider);
        assert_eq!(deciding.draft(), &written, "{why:?}");
    }
    for failure in [
        SendFailure::Unreachable,
        SendFailure::Refused,
        SendFailure::Other,
    ] {
        let mut provider = RecordingProvider::new(KEY, Answer::Low);
        let (deciding, document) =
            check(send(open_box(), Confirmation::Skip), &mut provider).sending();
        assert!(document.is_some());
        let deciding = deciding.sent(Err(failure));
        assert_eq!(
            deciding.stage(),
            &Stage::Reviewing {
                notice: Some(Notice::NotSent(failure))
            }
        );
        assert_eq!(deciding.draft(), &written, "{failure:?}");
    }
    let mut provider = RecordingProvider::new(KEY, Answer::Low);
    let (deciding, _) = check(send(open_box(), Confirmation::Skip), &mut provider).sending();
    assert_eq!(
        deciding.sent(Ok(())).draft(),
        &draft(None, ""),
        "only a sent decision empties the box"
    );
}

/// What the person and the app may do, in any order.
#[derive(Clone, Debug)]
enum Step {
    Send(Confirmation),
    Comment,
    Confirm,
    Cancel,
    Ask,
    Answer(u8),
    Read(u8),
    Gone,
    ReadExplanation,
    Sending,
    Sent(bool),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        prop_oneof![Just(Confirmation::Ask), Just(Confirmation::Skip)].prop_map(Step::Send),
        Just(Step::Comment),
        Just(Step::Confirm),
        Just(Step::Cancel),
        Just(Step::Ask),
        (0u8..3).prop_map(Step::Answer),
        (0u8..2).prop_map(Step::Read),
        Just(Step::Gone),
        Just(Step::ReadExplanation),
        Just(Step::Sending),
        any::<bool>().prop_map(Step::Sent),
    ]
}

fn is_prepared_or_confirming(stage: &Stage) -> bool {
    matches!(stage, Stage::Prepared(_) | Stage::Confirming(_))
}

proptest! {
    /// Whatever happens in between, each request the provider gets is the first since a send of the person's, and
    /// none is silent.
    #[test]
    fn every_request_follows_a_send_of_its_own(steps in prop::collection::vec(step(), 1..40)) {
        let mut provider = RecordingProvider::new(KEY, Answer::Low);
        let mut deciding = open_box();
        let mut has_unasked_send = false;
        let mut last = None;
        for step in steps {
            let is_send = matches!(step, Step::Send(_) | Step::Comment)
                && matches!(deciding.stage(), Stage::Reviewing { .. });
            deciding = match step {
                Step::Send(confirmation) => send(deciding, confirmation),
                Step::Comment => deciding.send(SendKind::Comment, Confirmation::Skip, &signer(KEY), envelope_id(2)),
                Step::Confirm => deciding.confirm(),
                Step::Cancel => deciding.cancel(),
                Step::Ask => {
                    let (next, request) = deciding.ask_presence();
                    if let Some(request) = request {
                        prop_assert!(has_unasked_send, "a request with no send of its own");
                        has_unasked_send = false;
                        last = Some(provider.sign(&request));
                    }
                    next
                }
                Step::Answer(0) => deciding.answered(last.take().unwrap_or(Outcome::Failed)),
                Step::Answer(1) => deciding.answered(Outcome::Cancelled),
                Step::Answer(_) => deciding.answered(Outcome::Failed),
                Step::Read(n) => deciding.read(Some(decidable(&["ship", "wait"], ["first", "second"][n as usize]))),
                Step::Gone => deciding.read(None),
                Step::ReadExplanation => deciding.read_explanation(),
                Step::Sending => deciding.sending().0,
                Step::Sent(true) => deciding.sent(Ok(())),
                Step::Sent(false) => deciding.sent(Err(SendFailure::Other)),
            };
            if is_send && is_prepared_or_confirming(deciding.stage()) {
                has_unasked_send = true;
            }
        }
        prop_assert!(provider.requests.iter().all(|request| !request.silent));
    }
}

#[test]
fn a_confirmation_asked_by_a_rewrite_is_spent_only_by_confirming() {
    let rewritten = Some(decidable(&["ship", "wait"], "second"));
    let read = open_box().read(rewritten).read_explanation();
    let confirming = send(read, Confirmation::Skip);
    assert!(matches!(confirming.stage(), Stage::Confirming(_)));
    let again = send(confirming.cancel(), Confirmation::Skip);
    assert!(
        matches!(again.stage(), Stage::Confirming(_)),
        "a cancel does not spend it: {:?}",
        again.stage()
    );
    let mut provider = RecordingProvider::new(KEY, Answer::Give(Outcome::Cancelled));
    let back = check(again.confirm(), &mut provider);
    assert!(
        matches!(send(back, Confirmation::Skip).stage(), Stage::Prepared(_)),
        "after a confirmed send the setting decides again"
    );
}

#[test]
fn nothing_typed_while_the_box_is_closed_changes_what_was_written() {
    let written = open_box().draft().clone();
    let other = draft(Some("wait"), "Hold on.");
    let cancelled = send(open_box(), Confirmation::Ask)
        .edit(other.clone())
        .cancel();
    assert_eq!(cancelled.draft(), &written, "typed during the confirmation");

    let (awaiting, _) = send(open_box(), Confirmation::Skip).ask_presence();
    let unsigned = awaiting.edit(other.clone()).answered(Outcome::Cancelled);
    assert_eq!(unsigned.draft(), &written, "typed during the check");

    let mut provider = RecordingProvider::new(KEY, Answer::Low);
    let (sending, _) = check(send(open_box(), Confirmation::Skip), &mut provider).sending();
    let not_sent = sending.edit(other.clone()).sent(Err(SendFailure::Other));
    assert_eq!(not_sent.draft(), &written, "typed while sending");

    assert_eq!(
        open_box().edit(other.clone()).draft(),
        &other,
        "the open box takes what is typed"
    );
}
