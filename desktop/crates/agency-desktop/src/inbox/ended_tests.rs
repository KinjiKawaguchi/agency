//! A kept decision that the key of the app may not send again: the box says so in one line with the reason behind the ⓘ, and the person's
//! press opens the box again. The press signs and sends nothing.
use super::confirm_tests::{asked, confirming, taken};
use super::decide_tests::{Rig, draft, first_key, stage};
use super::orgs_tests::{listed_in, sign_with_another_key};
use super::tests::Harness;
use agency_proto::{Envelope, EnvelopeId, Signed};
use desktop_decide::{KeptStore, NotWritten, SendFailure, Stage};
use gpui::TestAppContext;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

/// A store that keeps what it is given, and cannot drop anything until it is `freed`.
#[derive(Default)]
struct Stuck {
    kept: Mutex<Vec<Signed<Envelope>>>,
    asked_to_forget: Mutex<Vec<EnvelopeId>>,
    freed: AtomicBool,
}

impl KeptStore for Stuck {
    fn load(&self) -> Vec<Signed<Envelope>> {
        self.kept.lock().unwrap().clone()
    }

    fn keep(&self, document: &Signed<Envelope>) -> Result<(), NotWritten> {
        self.kept.lock().unwrap().push(document.clone());
        Ok(())
    }

    fn forget(&self, id: &EnvelopeId) -> Result<(), NotWritten> {
        self.asked_to_forget.lock().unwrap().push(id.clone());
        if !self.freed.load(Ordering::SeqCst) {
            return Err(NotWritten);
        }
        self.kept.lock().unwrap().retain(|kept| kept.body.id != *id);
        Ok(())
    }
}

/// A decision with a note, signed and posted with no answer, in a box that another key signs in since, which the request's org lists
/// alone.
fn kept_of_an_earlier_key(cx: &mut TestAppContext) -> (Harness<'_>, Rig, Arc<Stuck>) {
    let (app, rig) = confirming(cx, "because");
    unanswered_for_an_earlier_key(app, rig)
}

/// What the open confirmation shows is sent and has no answer, and another key signs in the box from then on. The node's list read for
/// it has the first key in another org alone.
fn unanswered_for_an_earlier_key(mut app: Harness<'_>, rig: Rig) -> (Harness<'_>, Rig, Arc<Stuck>) {
    let store = Arc::new(Stuck::default());
    let used = store.clone();
    app.view
        .update(&mut *app.visual, |view, _| view.use_kept_store(used));
    rig.node.lock().unwrap().answer = Err(SendFailure::Unreachable);
    app.click("confirm-send");
    assert!(matches!(stage(&mut app), Stage::Kept(_)));
    assert!(app.shows("decide-send-again") && !app.shows("decide-anew"));
    app.view.update(&mut *app.visual, |view, cx| {
        sign_with_another_key(view, cx);
        view.resend_where_listed(listed_in("lab"), cx);
    });
    app.visual.run_until_parked();
    (app, rig, store)
}

#[gpui::test]
fn a_kept_decision_that_cannot_go_again_says_so_with_the_reason_behind_the_mark(
    cx: &mut TestAppContext,
) {
    let (mut app, rig, _) = kept_of_an_earlier_key(cx);
    assert!(app.shows("decide-kept") && app.shows("decide-kept-note"));
    assert!(app.shows("decide-ended") && app.shows("decide-why") && app.shows("decide-anew"));
    assert!(!app.shows("decide-send-again"));
    assert!(!app.shows("decide-ended-why"));
    // The box stands in a narrow column, and the ⓘ is in it whatever the length of the line.
    let column = app.bounds("inbox-act").expect("the column is drawn");
    let mark = app.bounds("decide-why").expect("the mark is drawn");
    assert!(mark.right() <= column.right(), "{mark:?} in {column:?}");
    app.click("decide-why");
    assert!(app.shows("decide-ended-why"));
    app.click("decide-why");
    assert!(!app.shows("decide-ended-why"));
    assert!(matches!(stage(&mut app), Stage::Kept(_)));
    // An org that lists the key that signed it takes the same decision again.
    app.view.update(&mut *app.visual, |view, cx| {
        view.resend_where_listed(listed_in("acme"), cx);
    });
    assert!(app.shows("decide-send-again"));
    assert!(!app.shows("decide-ended") && !app.shows("decide-anew"));
    assert_eq!((asked(&rig), taken(&rig)), (1, 1));
}

#[gpui::test]
fn deciding_anew_opens_the_box_with_what_was_written_and_sends_nothing_by_itself(
    cx: &mut TestAppContext,
) {
    let (mut app, rig, store) = kept_of_an_earlier_key(cx);
    let first = store.load().remove(0).body.id;
    app.click("decide-anew");
    assert_eq!(stage(&mut app), Stage::Reviewing { notice: None });
    assert_eq!(draft(&mut app).choice.as_deref(), Some("a"));
    assert_eq!(draft(&mut app).text, "because");
    assert_eq!(
        (asked(&rig), taken(&rig)),
        (1, 1),
        "the press sends nothing"
    );
    assert_eq!(
        *store.asked_to_forget.lock().unwrap(),
        std::slice::from_ref(&first)
    );
    // The file could not be dropped: a read finds it, and the box stays the person's.
    app.reread();
    app.visual.run_until_parked();
    assert_eq!(store.load().len(), 1);
    assert_eq!(stage(&mut app), Stage::Reviewing { notice: None });
    // Each read tries again, and the file is gone once it can be dropped.
    store.freed.store(true, Ordering::SeqCst);
    app.reread();
    app.visual.run_until_parked();
    assert!(store.load().is_empty());
    assert_eq!(stage(&mut app), Stage::Reviewing { notice: None });
    app.click("decide-primary");
    app.click("confirm-send");
    assert_eq!(taken(&rig), 2);
    let second = rig.node.lock().unwrap().taken[1].body.id.clone();
    assert_ne!(second, first, "another decision, which the person signed");
}

/// A comment decides nothing, so it is written again and not decided again.
#[gpui::test]
fn a_kept_comment_that_cannot_go_again_is_written_again(cx: &mut TestAppContext) {
    let (mut app, rig) = confirming(cx, "because");
    app.click("confirm-cancel");
    app.click("decide-comment");
    let (mut app, rig, _) = unanswered_for_an_earlier_key(app, rig);
    assert!(app.shows("decide-ended") && app.shows("decide-write-again"));
    assert!(!app.shows("decide-anew") && !app.shows("decide-send-again"));
    app.click("decide-write-again");
    assert_eq!(stage(&mut app), Stage::Reviewing { notice: None });
    assert_eq!(draft(&mut app).text, "because");
    assert_eq!((asked(&rig), taken(&rig)), (1, 1));
}

/// No list was read yet for the key that signs now: whether the org lists the first one is not known, so nothing is said to have ended
/// and nothing is given up.
#[gpui::test]
fn a_kept_decision_has_not_ended_before_a_list_is_read(cx: &mut TestAppContext) {
    let (mut app, _, store) = kept_of_an_earlier_key(cx);
    app.view.update(&mut *app.visual, |view, cx| {
        sign_with_another_key(view, cx);
        view.decide_anew(cx);
    });
    app.visual.run_until_parked();
    assert!(matches!(stage(&mut app), Stage::Kept(_)));
    assert!(!app.shows("decide-ended") && !app.shows("decide-anew"));
    assert!(store.asked_to_forget.lock().unwrap().is_empty());
}

/// The press comes where no button is drawn for it: a decision that can go again is not given up.
#[gpui::test]
fn a_decision_that_can_still_go_again_is_not_given_up(cx: &mut TestAppContext) {
    let (mut app, _, store) = kept_of_an_earlier_key(cx);
    app.view.update(&mut *app.visual, |view, cx| {
        view.resend_where_listed(listed_in("acme"), cx);
        view.decide_anew(cx);
    });
    app.visual.run_until_parked();
    assert!(matches!(stage(&mut app), Stage::Kept(_)));
    assert!(store.asked_to_forget.lock().unwrap().is_empty());
    let key = first_key(&mut app);
    let is_ended = app
        .view
        .read_with(&*app.visual, |view, _| view.is_ended(&key));
    assert!(!is_ended);
}
