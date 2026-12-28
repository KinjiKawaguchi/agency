//! A decision whose post ended with no final answer may be kept by the node, so it is kept here too: the same envelope is
//! what is sent next (`docs/protocol.md`, `POST /api/orgs/<org>/teams/<team>/envelopes`), and nothing else is signed for
//! its request until the node has taken or refused it.
mod support;

use agency_proto::{Envelope, EnvelopeKind, Signed};
use desktop_decide::{Confirmation, Deciding, Notice, Provider, SendFailure, SendKind, Stage};
use proptest::prelude::*;
use support::{Answer, RecordingProvider, decidable, draft, envelope_id, signer};

const KEY: u8 = 9;

/// Every failure that does not say what the node did.
const UNANSWERED: [SendFailure; 3] = [
    SendFailure::Unreachable,
    SendFailure::SignInGone,
    SendFailure::Other,
];

fn provider() -> RecordingProvider {
    RecordingProvider::new(KEY, Answer::Low)
}

fn open_box() -> Deciding {
    Deciding::new(
        decidable(&["ship", "wait"], "first"),
        draft(Some("ship"), "Go ahead."),
    )
}

/// One press of send with the id `byte`, confirmed: the box after it, and what was given to the post, if anything was.
fn press(
    deciding: Deciding,
    byte: u8,
    provider: &mut RecordingProvider,
) -> (Deciding, Option<Signed<Envelope>>) {
    let sent = deciding.send(
        SendKind::Decide,
        Confirmation::Ask,
        &signer(KEY),
        envelope_id(byte),
    );
    let (asked, request) = sent.confirm().ask_presence();
    let answered = match request {
        Some(request) => {
            let outcome = provider.sign(&request);
            asked.answered(outcome)
        }
        None => asked,
    };
    answered.sending()
}

/// A decision signed and posted: the box, and the document that was posted.
fn posted(provider: &mut RecordingProvider) -> (Deciding, Signed<Envelope>) {
    let (deciding, document) = press(open_box(), 1, provider);
    (deciding, document.unwrap())
}

#[test]
fn a_decision_the_node_took_is_posted_once() {
    let mut provider = provider();
    let (deciding, _) = posted(&mut provider);
    let deciding = deciding.sent(Ok(()));
    assert!(matches!(deciding.stage(), Stage::Sent { .. }));
    assert!(press(deciding, 2, &mut provider).1.is_none());
}

#[test]
fn every_failure_but_a_refusal_keeps_the_document() {
    for failure in UNANSWERED {
        let (deciding, document) = posted(&mut provider());
        let kept = deciding.sent(Err(failure));
        assert_eq!(kept.stage(), &Stage::Kept(document), "{failure:?}");
    }
}

#[test]
fn a_refused_decision_may_be_made_anew() {
    for (failure, notice) in [
        (SendFailure::Refused, Notice::Refused),
        (SendFailure::DeviceNotAccepted, Notice::DeviceNotAccepted),
    ] {
        let mut provider = provider();
        let (deciding, first) = posted(&mut provider);
        let refused = deciding.sent(Err(failure));
        assert_eq!(
            refused.stage(),
            &Stage::Reviewing {
                notice: Some(notice)
            },
            "{failure:?}"
        );
        assert_eq!(refused.draft(), &draft(Some("ship"), "Go ahead."));
        let (_, second) = press(refused.edit(draft(Some("wait"), "")), 2, &mut provider);
        assert_ne!(second.unwrap().body.id, first.body.id);
    }
}

/// Once the app is added again the box says no more why its last send made nothing, and keeps what was written; a decision
/// the node may have stays kept.
#[test]
fn a_box_lets_go_of_its_notice_alone_and_of_no_kept_decision() {
    let (deciding, _) = posted(&mut provider());
    let mended = deciding
        .clone()
        .sent(Err(SendFailure::DeviceNotAccepted))
        .without_notice();
    assert_eq!(mended.stage(), &Stage::Reviewing { notice: None });
    assert_eq!(mended.draft(), &draft(Some("ship"), "Go ahead."));
    let kept = deciding.sent(Err(SendFailure::Unreachable));
    assert_eq!(kept.clone().without_notice(), kept);
}

#[test]
fn a_decision_the_node_may_have_is_not_followed_by_another_one() {
    for failure in UNANSWERED {
        let mut provider = provider();
        let (deciding, first) = posted(&mut provider);
        let deciding = deciding.sent(Err(failure)).edit(draft(Some("wait"), ""));
        let (_, second) = press(deciding, 2, &mut provider);
        assert_eq!(
            serde_json::to_vec(&second.unwrap()).unwrap(),
            serde_json::to_vec(&first).unwrap(),
            "{failure:?}: the same bytes, and no other decision"
        );
        assert_eq!(provider.requests.len(), 1, "the key is not asked again");
    }
}

#[test]
fn nothing_the_box_reads_or_is_told_lets_go_of_a_kept_document() {
    let (deciding, document) = posted(&mut provider());
    let kept = deciding.sent(Err(SendFailure::Other));
    let after = kept
        .edit(draft(Some("wait"), "No."))
        .read(Some(decidable(&["ship", "wait"], "rewritten")))
        .read_explanation()
        .read(None)
        .cancel();
    assert_eq!(after.stage(), &Stage::Kept(document));
    assert_eq!(after.draft(), &draft(Some("ship"), "Go ahead."));
}

/// The box of a kept decision that the person gives up is the one a refusal gives back, without a notice.
#[test]
fn a_decision_given_up_opens_the_box_with_what_was_written_and_the_next_one_is_another() {
    let mut provider = provider();
    let (deciding, first) = posted(&mut provider);
    let kept = deciding.sent(Err(SendFailure::Unreachable));
    let set_aside = kept.clone().with_aside(draft(Some("wait"), "More."));
    let (opened, given_up) = kept.decide_anew();
    assert_eq!(given_up, Some(first.body.id.clone()));
    assert_eq!(opened.stage(), &Stage::Reviewing { notice: None });
    assert_eq!(opened.draft(), &draft(Some("ship"), "Go ahead."));
    assert_eq!(provider.requests.len(), 1, "the key is not asked");
    assert!(opened.clone().sending().1.is_none(), "nothing is posted");
    let (_, second) = press(opened, 2, &mut provider);
    assert_ne!(second.unwrap().body.id, first.body.id);
    assert_eq!(
        set_aside.decide_anew().0.draft(),
        &draft(Some("wait"), "Go ahead.\n\nMore.")
    );
}

#[test]
fn a_decision_given_up_after_a_rewrite_holds_the_box_for_the_new_explanation() {
    let (deciding, _) = posted(&mut provider());
    let kept = deciding
        .sent(Err(SendFailure::Unreachable))
        .read(Some(decidable(&["ship", "wait"], "rewritten")));
    assert_eq!(kept.decide_anew().0.stage(), &Stage::Held);
}

#[test]
fn only_a_kept_decision_is_given_up() {
    let (sending, _) = posted(&mut provider());
    let sent = sending.clone().sent(Ok(()));
    for deciding in [open_box(), sending, sent] {
        assert_eq!(deciding.clone().decide_anew(), (deciding, None));
    }
}

#[test]
fn a_refusal_of_a_decision_sent_again_is_final() {
    let (deciding, _) = posted(&mut provider());
    let (again, _) = deciding.sent(Err(SendFailure::Unreachable)).sending();
    assert_eq!(
        again.sent(Err(SendFailure::Refused)).stage(),
        &Stage::Reviewing {
            notice: Some(Notice::Refused)
        }
    );
}

/// What the person and the app may do with a box whose decision the node may have, short of its final answer.
#[derive(Clone, Debug)]
enum Step {
    Press,
    Edit,
    Read(u8),
    Gone,
    ReadExplanation,
    Cancel,
    Unanswered(usize),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        Just(Step::Press),
        Just(Step::Edit),
        (0u8..2).prop_map(Step::Read),
        Just(Step::Gone),
        Just(Step::ReadExplanation),
        Just(Step::Cancel),
        (0..UNANSWERED.len()).prop_map(Step::Unanswered),
    ]
}

/// The box after `step`, and what it gave to the post. A press makes its decision with the id `byte`.
fn after(
    deciding: Deciding,
    step: &Step,
    byte: u8,
    provider: &mut RecordingProvider,
) -> (Deciding, Option<Signed<Envelope>>) {
    let next = match step {
        Step::Press => return press(deciding, byte, provider),
        Step::Edit => deciding.edit(draft(Some("wait"), "")),
        Step::Read(n) => {
            let explanation = ["first", "second"][usize::from(*n)];
            deciding.read(Some(decidable(&["ship", "wait"], explanation)))
        }
        Step::Gone => deciding.read(None),
        Step::ReadExplanation => deciding.read_explanation(),
        Step::Cancel => deciding.cancel(),
        Step::Unanswered(n) => deciding.sent(Err(UNANSWERED[*n])),
    };
    (next, None)
}

proptest! {
    /// Until the node takes or refuses it, the signed envelope is the only one the box ever gives to be posted, and the
    /// key is asked once.
    #[test]
    fn only_the_kept_document_is_posted_until_a_final_answer(steps in prop::collection::vec(step(), 1..40)) {
        let mut provider = provider();
        let (mut deciding, first) = posted(&mut provider);
        for (step, byte) in steps.iter().zip(2..) {
            let (next, document) = after(deciding, step, byte, &mut provider);
            if let Some(document) = document {
                prop_assert_eq!(&document, &first);
            }
            deciding = next;
            prop_assert!(
                matches!(deciding.stage(), Stage::Sending(document) | Stage::Kept(document) if document == &first),
                "{:?}", deciding.stage()
            );
        }
        prop_assert_eq!(provider.requests.len(), 1);
    }

    /// Wherever the person gives a kept decision up (`None`), its envelope is never posted again, and at most one that was
    /// not given up is. Each decision was signed for one press.
    #[test]
    fn a_decision_given_up_is_never_posted_again(
        steps in prop::collection::vec(prop::option::weighted(0.8, step()), 1..40),
    ) {
        let mut provider = provider();
        let (mut deciding, first) = posted(&mut provider);
        let mut open = Some(first);
        let mut given_up = Vec::new();
        for (step, byte) in steps.iter().zip(2..) {
            let Some(step) = step else {
                let (next, id) = deciding.decide_anew();
                if let Some(id) = id {
                    let document = open.take();
                    prop_assert_eq!(document.map(|document| document.body.id), Some(id.clone()));
                    given_up.push(id);
                }
                deciding = next;
                continue;
            };
            let (next, document) = after(deciding, step, byte, &mut provider);
            if let Some(document) = document {
                prop_assert!(!given_up.contains(&document.body.id));
                prop_assert!(open.as_ref().is_none_or(|open| open == &document));
                open = Some(document);
            }
            deciding = next;
        }
        prop_assert_eq!(provider.requests.len(), given_up.len() + usize::from(open.is_some()));
    }
}

#[test]
fn a_kept_box_says_whether_it_keeps_a_comment() {
    let (deciding, _) = posted(&mut provider());
    assert!(!deciding.keeps_comment(), "it is under way");
    assert!(!deciding.sent(Err(SendFailure::Other)).keeps_comment());
    let mut provider = provider();
    let confirming = open_box().send(
        SendKind::Comment,
        Confirmation::Ask,
        &signer(KEY),
        envelope_id(1),
    );
    let (asked, request) = confirming.confirm().ask_presence();
    let outcome = provider.sign(&request.unwrap());
    let sending = asked.answered(outcome).sending().0;
    assert!(sending.sent(Err(SendFailure::Other)).keeps_comment());
}

#[test]
fn a_sent_box_remembers_whether_it_sent_a_comment_or_a_decision() {
    let is_comment =
        |kind: EnvelopeKind, options: &[&str], send: SendKind, choice: Option<&str>| {
            let mut on = decidable(options, "first");
            on.answer_with.kind = kind;
            let mut provider = provider();
            let written = Deciding::new(on, draft(choice, "Go ahead."));
            let confirming = written.send(send, Confirmation::Ask, &signer(KEY), envelope_id(1));
            let (asked, request) = confirming.confirm().ask_presence();
            let outcome = provider.sign(&request.unwrap());
            match asked.answered(outcome).sending().0.sent(Ok(())).stage() {
                Stage::Sent { is_comment, .. } => *is_comment,
                stage => panic!("not sent: {stage:?}"),
            }
        };
    let options = ["ship", "wait"];
    let (answer, judge) = (EnvelopeKind::Answer, EnvelopeKind::Judge);
    assert!(is_comment(
        answer,
        &options,
        SendKind::Comment,
        Some("ship")
    ));
    assert!(!is_comment(
        answer,
        &options,
        SendKind::Decide,
        Some("ship")
    ));
    assert!(
        !is_comment(answer, &[], SendKind::Decide, None),
        "with no options, words are the answer"
    );
    assert!(
        !is_comment(judge, &options, SendKind::Comment, None),
        "a judgement is no comment"
    );
}
