//! One send, from the press to the node's answer: the provider is asked once, a resend keeps the message, and a new
//! send is a new message.
use agency_proto::message::MAX_AGE_SECONDS;
use desktop_talk::{Draft, Effect, Failure, PostAnswer, Sending, Taken, Unposted, Unsigned};
use proptest::prelude::*;

fn draft() -> Draft {
    Draft::check("Where are we on the sign-in page?").unwrap()
}

const AT: &str = "2026-12-08T09:00:00Z";
const BODY: &[u8] = b"the signed message";
const BUSY: Unposted = Unposted::Busy {
    retry_after_seconds: Some(5),
};

fn begun(id: &str) -> Sending {
    Sending::new().begin(draft(), id.into(), AT.into()).0
}

fn posting(id: &str) -> Sending {
    begun(id).signed(BODY.to_vec(), 5).0
}

fn failed(id: &str, why: Unposted) -> Sending {
    posting(id).posted(PostAnswer::Failed(why))
}

#[test]
fn a_send_asks_for_one_signature_with_the_id_and_time_it_was_made_with() {
    let (sending, effect) = Sending::new().begin(draft(), "id-1".into(), AT.into());
    assert_eq!(
        effect,
        Effect::Ask {
            id: "id-1".into(),
            at: AT.into()
        }
    );
    let (posting, effect) = sending.signed(BODY.to_vec(), 5);
    assert_eq!(
        effect,
        Effect::Post {
            id: "id-1".into(),
            body: BODY.to_vec()
        }
    );
    assert_eq!(
        posting.posted(PostAnswer::Taken(Taken::Queued)),
        Sending::Taken {
            id: "id-1".into(),
            how: Taken::Queued
        }
    );
}

#[test]
fn a_send_under_way_is_never_begun_again() {
    for under_way in [begun("id-1"), posting("id-1"), failed("id-1", BUSY)] {
        let (next, effect) = under_way.begin(draft(), "id-2".into(), AT.into());
        assert_eq!(next, under_way);
        assert_eq!(effect, Effect::Nothing);
    }
}

#[test]
fn a_send_that_was_taken_is_over_before_the_next_begins() {
    let taken = posting("id-1").posted(PostAnswer::Taken(Taken::Delivered));
    assert_eq!(
        taken.begin(draft(), "id-2".into(), AT.into()).1,
        Effect::Nothing
    );
    let (next, effect) = taken.finished().begin(draft(), "id-2".into(), AT.into());
    assert!(matches!(effect, Effect::Ask { .. }));
    assert!(matches!(next, Sending::Signing { .. }));
}

#[test]
fn the_id_of_the_send_before_is_not_a_new_one() {
    let after_taken = posting("id-1")
        .posted(PostAnswer::Taken(Taken::Queued))
        .finished();
    assert_eq!(
        after_taken.begin(draft(), "id-1".into(), AT.into()).1,
        Effect::Nothing
    );
    let (after_write_again, _) = failed("id-1", Unposted::Refused(None)).write_again();
    assert_eq!(
        after_write_again.begin(draft(), "id-1".into(), AT.into()).1,
        Effect::Nothing
    );
    assert!(matches!(
        after_write_again.begin(draft(), "id-2".into(), AT.into()).1,
        Effect::Ask { .. }
    ));
}

#[test]
fn a_busy_node_or_no_answer_is_posted_again_with_the_same_message_and_no_new_ask() {
    for why in [BUSY, Unposted::NotAnswering] {
        let failed = failed("id-1", why);
        let (next, effect) = failed.retry(10);
        assert_eq!(
            effect,
            Effect::Post {
                id: "id-1".into(),
                body: BODY.to_vec()
            }
        );
        assert!(
            matches!(&next, Sending::Posting { id, at, draft: kept, body } if id == "id-1" && at == AT && *kept == draft() && body == BODY)
        );
    }
}

#[test]
fn a_refusal_a_gone_sign_in_a_wrong_account_and_a_declined_signature_are_not_posted_again() {
    for why in [
        Unposted::Refused(Some("a reason".into())),
        Unposted::SignInGone,
        Unposted::DeviceNotAccepted,
        Unposted::NotAccount,
        Unposted::Expired,
    ] {
        let failed = failed("id-1", why);
        assert_eq!(failed.retry(10), (failed.clone(), Effect::Nothing));
    }
    let unsigned = begun("id-1").unsigned(Unsigned::Declined);
    assert_eq!(unsigned.retry(10), (unsigned.clone(), Effect::Nothing));
}

#[test]
fn a_signature_that_comes_back_past_the_hour_posts_nothing_and_says_it_expired() {
    let (on_time, effect) = begun("id-1").signed(BODY.to_vec(), MAX_AGE_SECONDS);
    assert_eq!(
        effect,
        Effect::Post {
            id: "id-1".into(),
            body: BODY.to_vec()
        },
        "an hour exactly is still taken"
    );
    assert_eq!(on_time, posting("id-1"));
    let (late, effect) = begun("id-1").signed(BODY.to_vec(), MAX_AGE_SECONDS + 1);
    assert_eq!(effect, Effect::Nothing);
    assert!(matches!(
        &late,
        Sending::Failed {
            why: Failure::Unposted(Unposted::Expired),
            draft: kept,
            ..
        } if *kept == draft()
    ));
    assert_eq!(late.retry(10), (late.clone(), Effect::Nothing));
    let (again, kept) = late.write_again();
    assert_eq!(kept, Some(draft()));
    assert_eq!(
        again,
        Sending::Idle {
            spent: Some("id-1".into())
        }
    );
}

#[test]
fn a_message_over_an_hour_old_is_not_posted_again_and_says_it_expired() {
    let failed = failed("id-1", Unposted::NotAnswering);
    let (kept, effect) = failed.retry(MAX_AGE_SECONDS);
    assert_eq!(
        effect,
        Effect::Post {
            id: "id-1".into(),
            body: BODY.to_vec()
        },
        "an hour exactly is still taken"
    );
    assert_eq!(kept, posting("id-1"));
    let (expired, effect) = failed.retry(MAX_AGE_SECONDS + 1);
    assert_eq!(effect, Effect::Nothing);
    assert!(matches!(
        expired,
        Sending::Failed {
            why: Failure::Unposted(Unposted::Expired),
            ..
        }
    ));
}

#[test]
fn writing_again_gives_the_words_back_and_spends_the_id() {
    for failed in [
        failed("id-1", Unposted::Refused(None)),
        failed("id-1", Unposted::Expired),
        failed("id-1", BUSY),
        begun("id-1").unsigned(Unsigned::NoQualifiedKey),
    ] {
        let (next, words) = failed.write_again();
        assert_eq!(words, Some(draft()));
        assert_eq!(
            next,
            Sending::Idle {
                spent: Some("id-1".into())
            }
        );
    }
}

#[test]
fn nothing_is_given_back_while_a_send_is_under_way_or_taken() {
    let taken = posting("id-1").posted(PostAnswer::Taken(Taken::Queued));
    for state in [Sending::new(), begun("id-1"), posting("id-1"), taken] {
        assert_eq!(state.write_again(), (state.clone(), None));
    }
}

#[derive(Clone, Debug)]
enum Step {
    Begin(u8),
    Signed,
    Unsigned,
    Answer(u8),
    Retry(bool),
    WriteAgain,
    Finished,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        (0u8..4).prop_map(Step::Begin),
        Just(Step::Signed),
        Just(Step::Unsigned),
        (0u8..7).prop_map(Step::Answer),
        any::<bool>().prop_map(Step::Retry),
        Just(Step::WriteAgain),
        Just(Step::Finished),
    ]
}

fn answer(kind: u8) -> PostAnswer {
    match kind {
        0 => PostAnswer::Taken(Taken::Queued),
        1 => PostAnswer::Taken(Taken::Delivered),
        2 => PostAnswer::Failed(BUSY),
        3 => PostAnswer::Failed(Unposted::NotAnswering),
        4 => PostAnswer::Failed(Unposted::Refused(None)),
        5 => PostAnswer::Failed(Unposted::SignInGone),
        6 => PostAnswer::Failed(Unposted::DeviceNotAccepted),
        _ => PostAnswer::Failed(Unposted::NotAccount),
    }
}

proptest! {
    #[test]
    fn whatever_the_order_a_send_asks_once_never_with_the_last_id_and_every_post_is_the_bytes_first_signed(steps in proptest::collection::vec(step(), 0..40)) {
        let mut state = Sending::new();
        let mut asked: Vec<String> = Vec::new();
        let mut current: Option<String> = None;
        let mut bodies: std::collections::HashMap<String, Vec<u8>> = std::collections::HashMap::new();
        for step in steps {
            let (next, effect) = match step {
                Step::Begin(n) => state.begin(draft(), format!("id-{n}"), AT.into()),
                Step::Signed => state.signed(format!("signed-{}", asked.len()).into_bytes(), 5),
                Step::Unsigned => (state.unsigned(Unsigned::Declined), Effect::Nothing),
                Step::Answer(kind) => (state.posted(answer(kind)), Effect::Nothing),
                Step::Retry(is_old) => state.retry(if is_old { MAX_AGE_SECONDS + 1 } else { 5 }),
                Step::WriteAgain => (state.write_again().0, Effect::Nothing),
                Step::Finished => (state.finished(), Effect::Nothing),
            };
            match &effect {
                Effect::Ask { id, .. } => {
                    prop_assert_ne!(asked.last(), Some(id), "asked twice in a row for {}", id);
                    asked.push(id.clone());
                    // The bytes belong to this send: an older send that had the same id (the generator reuses ids) is over.
                    bodies.remove(id);
                    current = Some(id.clone());
                }
                Effect::Post { id, body } => {
                    prop_assert_eq!(Some(id), current.as_ref());
                    let kept = bodies.entry(id.clone()).or_insert_with(|| body.clone());
                    prop_assert_eq!(&*kept, body, "a post of {} is not the bytes first signed", id);
                }
                Effect::Nothing => {}
            }
            state = next;
        }
    }
}

#[test]
fn only_a_failure_the_node_may_not_have_kept_can_be_sent_again() {
    for why in [BUSY, Unposted::NotAnswering] {
        assert!(failed("id-1", why).can_retry());
    }
    for why in [
        Unposted::Refused(None),
        Unposted::SignInGone,
        Unposted::DeviceNotAccepted,
        Unposted::NotAccount,
        Unposted::Expired,
    ] {
        assert!(!failed("id-1", why.clone()).can_retry(), "{why:?}");
    }
    for state in [
        Sending::new(),
        begun("id-1"),
        posting("id-1"),
        begun("id-1").unsigned(Unsigned::Declined),
        posting("id-1").posted(PostAnswer::Taken(Taken::Queued)),
    ] {
        assert!(!state.can_retry(), "{state:?}");
    }
}

#[test]
fn what_a_send_is_doing_and_why_it_failed_can_be_asked() {
    let idle = Sending::new();
    assert!(!idle.is_signing() && !idle.is_posting() && idle.failure().is_none());
    let signing = begun("id-1");
    assert!(signing.is_signing() && !signing.is_posting() && signing.failure().is_none());
    let posting = posting("id-1");
    assert!(posting.is_posting() && !posting.is_signing() && posting.failure().is_none());
    let taken = posting.posted(PostAnswer::Taken(Taken::Queued));
    assert!(!taken.is_signing() && !taken.is_posting() && taken.failure().is_none());
    assert_eq!(
        failed("id-1", Unposted::NotAccount).failure(),
        Some(&Failure::Unposted(Unposted::NotAccount))
    );
    assert_eq!(
        begun("id-1").unsigned(Unsigned::Declined).failure(),
        Some(&Failure::Unsigned(Unsigned::Declined))
    );
}
