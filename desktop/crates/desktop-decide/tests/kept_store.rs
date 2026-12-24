//! A signed envelope is in the store from before it is posted until the node's answer is final.
mod support;

use agency_proto::{Envelope, EnvelopeId, Signed};
use desktop_decide::{
    Confirmation, Deciding, KeptStore, NotWritten, Provider, SendFailure, SendKind, Stage,
    post_kept,
};
use std::sync::Mutex;
use support::{Answer, RecordingProvider, decidable, draft, envelope_id, signer};

#[derive(Default)]
struct Store {
    kept: Mutex<Vec<Signed<Envelope>>>,
    is_full: bool,
}

impl KeptStore for Store {
    fn load(&self) -> Vec<Signed<Envelope>> {
        self.kept.lock().unwrap().clone()
    }

    fn keep(&self, document: &Signed<Envelope>) -> Result<(), NotWritten> {
        if self.is_full {
            return Err(NotWritten);
        }
        self.kept.lock().unwrap().push(document.clone());
        Ok(())
    }

    fn forget(&self, id: &EnvelopeId) -> Result<(), NotWritten> {
        self.kept.lock().unwrap().retain(|kept| kept.body.id != *id);
        Ok(())
    }
}

fn document() -> Signed<Envelope> {
    let mut provider = RecordingProvider::new(9, Answer::Low);
    let written = Deciding::new(
        decidable(&["ship"], "first"),
        draft(Some("ship"), "Go ahead."),
    );
    let confirming = written.send(
        SendKind::Decide,
        Confirmation::Ask,
        &signer(9),
        envelope_id(1),
    );
    let (asked, request) = confirming.confirm().ask_presence();
    let outcome = provider.sign(&request.unwrap());
    asked.answered(outcome).sending().1.unwrap()
}

#[test]
fn the_envelope_is_kept_while_it_is_posted_and_after_an_answer_that_is_not_final() {
    for (answer, is_left) in [
        (Ok(()), false),
        (Err(SendFailure::Refused), false),
        (Err(SendFailure::Unreachable), true),
        (Err(SendFailure::SignInGone), true),
        (Err(SendFailure::Other), true),
    ] {
        let store = Store::default();
        let document = document();
        let result = post_kept(&store, &document, |posted| {
            assert_eq!(
                store.load(),
                std::slice::from_ref(posted),
                "kept before it goes"
            );
            answer
        });
        assert_eq!(result, answer);
        assert_eq!(!store.load().is_empty(), is_left, "{answer:?}");
    }
}

#[test]
fn a_store_that_cannot_be_written_does_not_hold_the_decision_back() {
    let store = Store {
        is_full: true,
        ..Store::default()
    };
    let mut is_posted = false;
    let result = post_kept(&store, &document(), |_| {
        is_posted = true;
        Ok(())
    });
    assert!(is_posted);
    assert_eq!(result, Ok(()));
}

#[test]
fn a_box_made_of_a_kept_envelope_sends_the_same_one_and_gives_back_what_was_written_when_refused() {
    let document = document();
    let kept = Deciding::kept(decidable(&["ship"], "first"), document.clone());
    assert_eq!(kept.stage(), &Stage::Kept(document.clone()));
    assert_eq!(kept.draft(), &draft(Some("ship"), "Go ahead."));
    let (sending, posted) = kept.sending();
    assert_eq!(posted, Some(document));
    let refused = sending.sent(Err(SendFailure::Refused));
    assert_eq!(refused.draft(), &draft(Some("ship"), "Go ahead."));
}
