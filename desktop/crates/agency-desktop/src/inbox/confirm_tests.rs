//! The confirmation and what follows it, drawn: the decision said back before the key is asked, a cancel that says
//! nothing, a decision signed and sent once, and each way it can fail.
use super::SignInGone;
use super::confirm::Signing;
use super::decide_tests::{
    Rig, can_sign, decision, draft, first_key, focus_note, open_first, press, signer, stage,
};
use super::tests::{Harness, start};
use crate::pair::{AddThisApp, SigningLost};
use agency_proto::Id;
use desktop_decide::{Deciding, NoDocument, NotPrepared, Notice, Outcome, SendFailure, Stage};
use desktop_words::Words;
use gpui::TestAppContext;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

fn ready(cx: &mut TestAppContext) -> (Harness<'_>, Rig) {
    let mut app = start(cx, Words::English, decision("one"));
    let rig = can_sign(&mut app);
    open_first(&mut app);
    (app, rig)
}

/// The note written and option 1 picked, then Ctrl+Enter: the confirmation is open.
pub(super) fn confirming<'a>(cx: &'a mut TestAppContext, note: &str) -> (Harness<'a>, Rig) {
    let (mut app, rig) = ready(cx);
    press(&mut app, "1");
    if !note.is_empty() {
        focus_note(&mut app);
        app.visual.simulate_input(note);
        app.visual.run_until_parked();
    }
    press(&mut app, "ctrl-enter");
    (app, rig)
}

pub(super) fn asked(rig: &Rig) -> usize {
    rig.key.lock().unwrap().asked
}

pub(super) fn taken(rig: &Rig) -> usize {
    rig.node.lock().unwrap().taken.len()
}

#[gpui::test]
fn the_decision_is_said_back_before_the_key_is_asked(cx: &mut TestAppContext) {
    let (mut app, rig) = confirming(cx, "because");
    assert!(matches!(stage(&mut app), Stage::Confirming(_)));
    assert!(app.shows("confirm-sheet") && app.shows("confirm-summary"));
    assert!(app.shows("confirm-note"), "the words written are said back");
    assert_eq!(
        (asked(&rig), taken(&rig)),
        (0, 0),
        "nothing is asked or sent yet"
    );
}

#[gpui::test]
fn words_that_were_not_written_are_not_said_back(cx: &mut TestAppContext) {
    let (mut app, _rig) = confirming(cx, "");
    assert!(app.shows("confirm-summary") && !app.shows("confirm-note"));
}

#[gpui::test]
fn a_cancel_says_nothing_asks_nothing_and_keeps_what_was_written(cx: &mut TestAppContext) {
    let (mut app, rig) = confirming(cx, "because");
    app.click("confirm-cancel");
    assert_eq!(stage(&mut app), Stage::Reviewing { notice: None });
    assert!(!app.shows("confirm-sheet") && !app.shows("decide-notice"));
    assert_eq!(draft(&mut app).choice.as_deref(), Some("a"));
    assert_eq!(draft(&mut app).text, "because");
    assert_eq!((asked(&rig), taken(&rig)), (0, 0));
}

#[gpui::test]
fn escape_cancels_the_confirmation_too(cx: &mut TestAppContext) {
    let (mut app, rig) = confirming(cx, "");
    press(&mut app, "escape");
    assert_eq!(stage(&mut app), Stage::Reviewing { notice: None });
    assert_eq!((asked(&rig), taken(&rig)), (0, 0));
}

#[gpui::test]
fn the_confirmed_decision_is_signed_and_sent_once_and_says_nothing_of_it(cx: &mut TestAppContext) {
    let (mut app, rig) = confirming(cx, "because");
    let reads = app.calls();
    app.click("confirm-send");
    app.visual.run_until_parked();
    assert_eq!((asked(&rig), taken(&rig)), (1, 1));
    assert!(matches!(stage(&mut app), Stage::Sent { .. }));
    assert!(!app.shows("decide-box") && !app.shows("confirm-sheet"));
    assert!(!app.shows("decide-notice"), "no word that it was sent");
    assert_eq!(
        app.calls(),
        reads + 1,
        "the inbox is read again, to drop the request"
    );
}

#[gpui::test]
fn enter_confirms_and_a_press_outside_cancels(cx: &mut TestAppContext) {
    let (mut app, rig) = confirming(cx, "because");
    press(&mut app, "enter");
    app.visual.run_until_parked();
    assert_eq!((asked(&rig), taken(&rig)), (1, 1));
    let (mut app, rig) = confirming(cx, "");
    let backdrop = app.visual.debug_bounds("decide-sheet-backdrop").unwrap();
    app.visual.simulate_click(
        backdrop.origin + gpui::point(gpui::px(2.), gpui::px(2.)),
        gpui::Modifiers::default(),
    );
    app.visual.run_until_parked();
    assert_eq!(stage(&mut app), Stage::Reviewing { notice: None });
    assert_eq!(asked(&rig), 0);
}

#[gpui::test]
fn under_the_confirmation_a_number_picks_nothing(cx: &mut TestAppContext) {
    let (mut app, _rig) = confirming(cx, "");
    press(&mut app, "2");
    assert_eq!(draft(&mut app).choice.as_deref(), Some("a"));
}

#[gpui::test]
fn under_the_confirmation_the_number_of_the_picked_option_does_not_let_go_of_it(
    cx: &mut TestAppContext,
) {
    let (mut app, _rig) = confirming(cx, "");
    press(&mut app, "1");
    assert_eq!(draft(&mut app).choice.as_deref(), Some("a"));
    assert!(matches!(stage(&mut app), Stage::Confirming(_)));
}

#[gpui::test]
fn a_cancelled_check_says_nothing_and_a_failed_one_says_so(cx: &mut TestAppContext) {
    let (mut app, rig) = confirming(cx, "because");
    rig.key.lock().unwrap().answer = Some(Outcome::Cancelled);
    app.click("confirm-send");
    app.visual.run_until_parked();
    assert_eq!(
        stage(&mut app),
        Stage::Reviewing {
            notice: Some(Notice::NoDocument(NoDocument::Cancelled))
        }
    );
    assert!(
        !app.shows("decide-notice"),
        "the person cancelled it themselves"
    );
    assert_eq!(draft(&mut app).text, "because");
    assert_eq!(taken(&rig), 0);
    press(&mut app, "ctrl-enter");
    rig.key.lock().unwrap().answer = Some(Outcome::Failed);
    app.click("confirm-send");
    app.visual.run_until_parked();
    assert!(app.shows("decide-notice"));
    assert_eq!(taken(&rig), 0, "a failed key is not retried");
    assert_eq!(asked(&rig), 2);
}

#[gpui::test]
fn a_decision_the_node_refused_is_back_in_the_box_with_why(cx: &mut TestAppContext) {
    let (mut app, rig) = confirming(cx, "because");
    rig.node.lock().unwrap().answer = Err(SendFailure::Refused);
    app.click("confirm-send");
    app.visual.run_until_parked();
    assert_eq!(taken(&rig), 1);
    assert_eq!(
        stage(&mut app),
        Stage::Reviewing {
            notice: Some(Notice::Refused)
        }
    );
    assert!(app.shows("decide-notice") && app.shows("decide-box"));
    assert!(
        !app.shows("decide-add"),
        "adding the app mends no such refusal"
    );
    assert_eq!(draft(&mut app).text, "because");
}

#[gpui::test]
fn a_decision_with_no_answer_is_sent_again_as_it_was_signed(cx: &mut TestAppContext) {
    let (mut app, rig) = confirming(cx, "because");
    rig.node.lock().unwrap().answer = Err(SendFailure::Unreachable);
    app.click("confirm-send");
    app.visual.run_until_parked();
    assert!(matches!(stage(&mut app), Stage::Kept(_)));
    assert!(app.shows("decide-kept") && app.shows("decide-kept-note"));
    assert!(
        !app.shows("decide-box") && !app.shows("decide-notice"),
        "nothing to write another decision in, and no word that it was not sent"
    );
    press(&mut app, "2");
    press(&mut app, "ctrl-enter");
    assert_eq!((asked(&rig), taken(&rig)), (1, 1), "no second decision");
    app.click("decide-send-again");
    app.visual.run_until_parked();
    assert!(matches!(stage(&mut app), Stage::Kept(_)));
    rig.node.lock().unwrap().answer = Ok(());
    app.click("decide-send-again");
    app.visual.run_until_parked();
    assert!(matches!(stage(&mut app), Stage::Sent { .. }));
    assert_eq!(asked(&rig), 1, "the key is asked for the first send only");
    let posted = rig.node.lock().unwrap().taken.clone();
    assert_eq!(posted.len(), 3);
    assert!(posted.iter().all(|document| document == &posted[0]));
}

#[gpui::test]
fn a_decision_that_finds_the_sign_in_gone_tells_the_app_and_is_kept(cx: &mut TestAppContext) {
    let (mut app, rig) = confirming(cx, "because");
    let told = Arc::new(AtomicUsize::new(0));
    let counted = told.clone();
    let view = app.view.clone();
    app.visual.update(|_, cx| {
        cx.subscribe(&view, move |_, _: &SignInGone, _| {
            counted.fetch_add(1, Ordering::SeqCst);
        })
        .detach();
    });
    rig.node.lock().unwrap().answer = Err(SendFailure::SignInGone);
    app.click("confirm-send");
    app.visual.run_until_parked();
    assert_eq!(told.load(Ordering::SeqCst), 1);
    assert!(matches!(stage(&mut app), Stage::Kept(_)));
    let next = app
        .view
        .read_with(&*app.visual, |view, _| view.unresolved());
    let key = first_key(&mut app);
    assert!(matches!(
        next.get(&key).map(Deciding::stage),
        Some(Stage::Kept(_))
    ));
}

#[gpui::test]
fn each_notice_has_its_own_words(cx: &mut TestAppContext) {
    let (app, _rig) = ready(cx);
    let words = Words::English;
    let say = |notice| {
        app.view
            .read_with(&*app.visual, |view, _| view.notice_words(notice))
    };
    assert_eq!(say(Notice::NoDocument(NoDocument::Cancelled)), None);
    assert_eq!(say(Notice::NotPrepared(NotPrepared::Shape)), None);
    assert_eq!(
        say(Notice::NoDocument(NoDocument::KeyInvalidated)).as_deref(),
        Some(words.signing_key_gone())
    );
    for why in [
        NoDocument::ProviderFailed,
        NoDocument::Malformed,
        NoDocument::DoesNotVerify,
        NoDocument::SilentContext,
    ] {
        assert_eq!(
            say(Notice::NoDocument(why)).as_deref(),
            Some(words.signing_failed())
        );
    }
    for refused in [Notice::Refused, Notice::DeviceNotAccepted] {
        assert_eq!(
            say(refused),
            Some(words.write_failure(words.send_failed(), words.sign_in_not_accepted()))
        );
    }
}

/// The losses of the signing key that the box tells the app from now on.
fn losses(app: &mut Harness<'_>) -> Arc<Mutex<Vec<SigningLost>>> {
    let told = Arc::new(Mutex::new(Vec::new()));
    let kept = told.clone();
    let view = app.view.clone();
    app.visual.update(|_, cx| {
        cx.subscribe(&view, move |_, lost: &SigningLost, _| {
            kept.lock().unwrap().push(lost.clone());
        })
        .detach();
    });
    told
}

fn set_signing(app: &mut Harness<'_>, signing: Signing) {
    app.view
        .update(&mut *app.visual, |view, cx| view.set_signing(signing, cx));
    app.visual.run_until_parked();
}

/// Once the app says it is not added, the box says why the last send made nothing, over the button that adds the app; once it
/// is added again, only what was written is left.
#[gpui::test]
fn a_key_that_signs_nothing_more_is_told_to_the_app_and_the_box_offers_to_add_it(
    cx: &mut TestAppContext,
) {
    let (mut app, rig) = confirming(cx, "because");
    let told = losses(&mut app);
    rig.key.lock().unwrap().answer = Some(Outcome::KeyInvalidated);
    app.click("confirm-send");
    app.visual.run_until_parked();
    let device = signer().device;
    assert_eq!(*told.lock().unwrap(), [SigningLost { device }]);
    let ready = app
        .view
        .read_with(&*app.visual, |view, _| view.signing().clone());
    set_signing(&mut app, Signing::NotAdded);
    assert!(app.shows("decide-notice") && app.shows("decide-add"));
    assert!(!app.shows("decide-primary"));
    assert_eq!(draft(&mut app).text, "because");
    set_signing(&mut app, ready);
    assert_eq!(stage(&mut app), Stage::Reviewing { notice: None });
    assert_eq!(draft(&mut app).text, "because");
}

/// The request's org does not list this app, and another org of the account may: the box offers the page beside its own
/// buttons, the app is told of no loss, and the box signs on.
#[gpui::test]
fn a_decision_refused_for_the_app_offers_the_page_in_its_box_and_leaves_the_key_in_use(
    cx: &mut TestAppContext,
) {
    let (mut app, rig) = confirming(cx, "because");
    let told = losses(&mut app);
    let pages = Arc::new(Mutex::new(Vec::new()));
    let kept = pages.clone();
    let view = app.view.clone();
    app.visual.update(|_, cx| {
        cx.subscribe(&view, move |_, add: &AddThisApp, _| {
            kept.lock().unwrap().push(add.refused_by.clone());
        })
        .detach();
    });
    rig.node.lock().unwrap().answer = Err(SendFailure::DeviceNotAccepted);
    app.click("confirm-send");
    app.visual.run_until_parked();
    assert!(told.lock().unwrap().is_empty());
    let ready = app
        .view
        .read_with(&*app.visual, |view, _| view.signing().clone());
    assert!(matches!(ready, Signing::Ready(_)));
    assert!(app.shows("decide-notice") && app.shows("decide-primary"));
    assert_eq!(draft(&mut app).text, "because");
    app.click("decide-add");
    let refused_by = Some(Id::parse("acme").unwrap());
    assert_eq!(
        *pages.lock().unwrap(),
        [refused_by],
        "the page is wanted for that org"
    );
    set_signing(&mut app, ready);
    assert_eq!(stage(&mut app), Stage::Reviewing { notice: None });
    assert_eq!(draft(&mut app).text, "because");
}

#[gpui::test]
fn any_other_end_of_a_send_says_nothing_of_the_key(cx: &mut TestAppContext) {
    for outcome in [Outcome::Cancelled, Outcome::Failed, Outcome::SilentContext] {
        let (mut app, rig) = confirming(cx, "");
        let told = losses(&mut app);
        rig.key.lock().unwrap().answer = Some(outcome);
        app.click("confirm-send");
        app.visual.run_until_parked();
        assert!(told.lock().unwrap().is_empty());
    }
    for answer in [
        Ok(()),
        Err(SendFailure::Refused),
        Err(SendFailure::DeviceNotAccepted),
        Err(SendFailure::Unreachable),
        Err(SendFailure::SignInGone),
        Err(SendFailure::Other),
    ] {
        let (mut app, rig) = confirming(cx, "");
        let told = losses(&mut app);
        rig.node.lock().unwrap().answer = answer;
        app.click("confirm-send");
        app.visual.run_until_parked();
        assert!(told.lock().unwrap().is_empty(), "{answer:?}");
    }
}

/// The talk box may find the key gone while a decision is being confirmed, or while the key is asked for one: the
/// confirmation closes, and what the key does sign goes on through the client it was asked for.
#[gpui::test]
fn a_key_that_goes_while_a_decision_is_made_leaves_none_that_is_stuck(cx: &mut TestAppContext) {
    let (mut app, rig) = confirming(cx, "because");
    set_signing(&mut app, Signing::NotAdded);
    assert_eq!(stage(&mut app), Stage::Reviewing { notice: None });
    assert!(!app.shows("confirm-sheet"));
    assert_eq!((asked(&rig), taken(&rig)), (0, 0));
    let (mut app, rig) = confirming(cx, "because");
    app.view.update(&mut *app.visual, |view, cx| {
        view.confirm_send(cx);
        view.set_signing(Signing::NotAdded, cx);
    });
    app.visual.run_until_parked();
    assert_eq!((asked(&rig), taken(&rig)), (1, 1));
    assert!(matches!(stage(&mut app), Stage::Sent { .. }));
}
