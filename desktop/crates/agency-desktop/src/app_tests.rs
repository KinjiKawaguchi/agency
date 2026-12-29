use super::AppView;
use crate::{
    frame::FrameView,
    inbox::{SignInGone, decide_tests::kept_decisions},
    signin::{Bridge, SignInView, fake::Fake},
};
use desktop_client::{NodeOrigin, signin::TokenKey};
use desktop_inbox::SignInScreen;
use desktop_talk::Place;
use desktop_words::Words;
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use gpui_component::Root;
use std::{thread, time::Duration};

/// A node nothing listens on: a sign-in that reaches it finds the node unreachable, and no read leaves the machine.
const ORIGIN: &str = "http://127.0.0.1:1";
const TOKEN: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

fn setup(cx: &mut TestAppContext, platform: Fake) -> (Entity<AppView>, &mut VisualTestContext) {
    setup_within(cx, platform, Duration::from_secs(5))
}

/// `within` is how long the app's calls to the store wait for this thread, which serves them between its own
/// steps.
fn setup_within(
    cx: &mut TestAppContext,
    platform: Fake,
    within: Duration,
) -> (Entity<AppView>, &mut VisualTestContext) {
    cx.update(gpui_component::init);
    let bridge = cx.update(|cx| Bridge::serve_within(platform, cx, within));
    let mut view = None;
    let (_, visual) = cx.add_window_view(|window, cx| {
        let app = cx.new(|cx| {
            AppView::new(
                NodeOrigin::new(ORIGIN).unwrap(),
                Words::Japanese,
                bridge,
                window,
                cx,
            )
        });
        view = Some(app.clone());
        Root::new(app, window, cx)
    });
    (view.unwrap(), visual)
}

/// Serves the main thread's side of the bridge, and the app's own tasks, until `done` or about five seconds.
fn until(visual: &mut VisualTestContext, done: impl Fn(&mut VisualTestContext) -> bool) -> bool {
    for _ in 0..500 {
        visual.run_until_parked();
        if done(visual) {
            return true;
        }
        thread::sleep(Duration::from_millis(10));
    }
    false
}

fn shows(selector: &'static str) -> impl Fn(&mut VisualTestContext) -> bool {
    move |visual| visual.debug_bounds(selector).is_some()
}

#[gpui::test]
fn a_store_with_nothing_kept_starts_at_the_invitation_with_the_node_named(cx: &mut TestAppContext) {
    let (app, visual) = setup(cx, Fake::default());
    assert!(until(visual, shows("signin-fresh")));
    assert!(visual.debug_bounds("signin-control").is_some());
    let shown = app.read_with(visual, |app, _| app.shown.clone().unwrap());
    assert!(shown.downcast::<SignInView>().is_ok());
}

#[gpui::test]
fn a_pointer_whose_token_is_gone_starts_at_an_expired_sign_in(cx: &mut TestAppContext) {
    let platform = Fake::keeping(ORIGIN, "alice", TOKEN);
    platform
        .kept
        .borrow_mut()
        .retain(|name, _| name.starts_with("agency-desktop-account:"));
    let (_, visual) = setup(cx, platform);
    assert!(until(visual, shows("signin-expired")));
}

#[gpui::test]
fn a_store_that_cannot_be_reached_starts_at_no_secret_store_not_the_invitation(
    cx: &mut TestAppContext,
) {
    let platform = Fake::default();
    *platform.is_failing.borrow_mut() = true;
    let (_, visual) = setup(cx, platform);
    assert!(until(visual, shows("signin-no-store")));
    assert!(visual.debug_bounds("signin-fresh").is_none());
}

#[gpui::test]
fn a_kept_token_starts_the_inbox_and_no_sign_in(cx: &mut TestAppContext) {
    // The inbox's first read asks the store through the bridge, which this thread serves only between its steps:
    // the read gives up quickly here and is told as a failure, which this test does not look at.
    let (app, visual) = setup_within(
        cx,
        Fake::keeping(ORIGIN, "alice", TOKEN),
        Duration::from_millis(100),
    );
    for _ in 0..500 {
        let shown = app.read_with(visual, |app, _| app.shown.clone());
        if let Some(shown) = shown {
            assert!(
                shown.downcast::<FrameView>().is_ok(),
                "the signed-in frame, not the sign-in"
            );
            return;
        }
        visual.executor().run_until_parked();
        thread::sleep(Duration::from_millis(10));
    }
    panic!("no screen was shown");
}

/// The app signed in with its kept token, and the frame it shows.
fn signed_in(
    cx: &mut TestAppContext,
) -> (Entity<AppView>, Entity<FrameView>, &mut VisualTestContext) {
    let (app, visual) = setup_within(
        cx,
        Fake::keeping(ORIGIN, "alice", TOKEN),
        Duration::from_millis(100),
    );
    let frame = |visual: &mut VisualTestContext| {
        app.read_with(visual, |app, _| app.shown.clone())
            .and_then(|shown| shown.downcast::<FrameView>().ok())
    };
    assert!(until(visual, |visual| frame(visual).is_some()));
    let frame = frame(visual).unwrap();
    (app, frame, visual)
}

#[gpui::test]
fn a_frame_that_finds_the_sign_in_gone_leads_to_an_expired_sign_in(cx: &mut TestAppContext) {
    let (_, frame, visual) = signed_in(cx);
    frame.update(visual, |_, cx| cx.emit(SignInGone));
    assert!(until(visual, shows("signin-expired")));
}

/// An app whose sign-in ended with a decision still unanswered, then signed in as `account`: whether the new inbox has
/// the decision. Each case has an app of its own: the background reads of one would hold up the start of the next.
fn is_carried_to(cx: &mut TestAppContext, account: &str) -> bool {
    let (app, frame, visual) = signed_in(cx);
    let kept = kept_decisions(visual);
    let inbox = frame.read_with(visual, |frame, _| frame.inbox().clone());
    inbox.update(visual, |view, _| view.begin_with(kept));
    frame.update(visual, |_, cx| cx.emit(SignInGone));
    assert!(until(visual, shows("signin-expired")));
    let key = TokenKey::new(&NodeOrigin::new(ORIGIN).unwrap(), account).unwrap();
    visual.update(|window, cx| app.update(cx, |app, cx| app.show_inbox(&key, window, cx)));
    let next = app
        .read_with(visual, |app, _| app.shown.clone())
        .and_then(|shown| shown.downcast::<FrameView>().ok())
        .unwrap();
    next.read_with(visual, |frame, cx| {
        !frame.inbox().read(cx).unresolved().is_empty()
    })
}

#[gpui::test]
fn a_kept_decision_goes_on_to_the_next_inbox_of_its_account(cx: &mut TestAppContext) {
    assert!(is_carried_to(cx, "alice"));
}

#[gpui::test]
fn a_kept_decision_does_not_go_to_another_accounts_inbox(cx: &mut TestAppContext) {
    assert!(!is_carried_to(cx, "bob"));
}

#[gpui::test]
fn signing_in_opens_the_browser_at_the_nodes_handoff_and_cancel_goes_back_to_the_invitation(
    cx: &mut TestAppContext,
) {
    let platform = Fake::default();
    let opened = platform.opened.clone();
    let (_, visual) = setup(cx, platform);
    assert!(until(visual, shows("signin-fresh")));
    let control = visual.debug_bounds("signin-control").unwrap();
    visual.simulate_click(control.center(), Modifiers::default());
    assert!(until(visual, shows("signin-waiting")), "the port is told");
    let urls = opened.borrow().clone();
    assert_eq!(urls.len(), 1);
    assert!(
        urls[0].starts_with("http://127.0.0.1:1/app/handoff?"),
        "{}",
        urls[0]
    );
    assert!(urls[0].contains("via=loopback"));
    let control = visual.debug_bounds("signin-control").unwrap();
    visual.simulate_click(control.center(), Modifiers::default());
    assert!(until(visual, shows("signin-fresh")), "a cancel is no error");
    assert_eq!(opened.borrow().len(), 1, "cancel opens nothing");
}

#[gpui::test]
fn the_words_in_a_talk_box_are_still_there_after_the_sign_in_ended_and_came_back(
    cx: &mut TestAppContext,
) {
    let (app, visual) = setup_within(
        cx,
        Fake::keeping(ORIGIN, "alice", TOKEN),
        Duration::from_millis(100),
    );
    assert!(until(visual, |visual| {
        app.read_with(visual, |app, _| app.shown.is_some())
    }));
    let talk_of = |app: &Entity<AppView>, visual: &mut VisualTestContext| {
        let shown = app.read_with(visual, |app, _| app.shown.clone()).unwrap();
        let Ok(frame) = shown.downcast::<FrameView>() else {
            panic!("the signed-in frame");
        };
        frame.read_with(visual, |frame, _| frame.talk().clone())
    };
    let place = Place {
        org: "acme".into(),
        team: "app".into(),
        talk_with: desktop_client::talk::TalkWith::new("lead").unwrap(),
    };
    let before = talk_of(&app, visual).read_with(visual, |talk, _| talk.drafts());
    before.keep(&place, "words typed before the sign-in ended");
    // The sign-in ended (the sign-in screen) and came back (the inbox and talk built again).
    let key = TokenKey::new(&NodeOrigin::new(ORIGIN).unwrap(), "alice").unwrap();
    visual.update(|window, cx| {
        app.update(cx, |app, cx| {
            app.show_sign_in(SignInScreen::Expired, window, cx);
            app.show_inbox(&key, window, cx);
        })
    });
    let after = talk_of(&app, visual).read_with(visual, |talk, _| talk.drafts());
    assert_eq!(after.of(&place), "words typed before the sign-in ended");
    let other = Place {
        talk_with: desktop_client::talk::TalkWith::new("designer").unwrap(),
        ..place
    };
    assert_eq!(after.of(&other), "");
}
/// The words one account wrote are not shown to another account that signs in on the same app after the sign-in ended.
#[gpui::test]
fn words_in_a_box_are_not_shown_to_another_account_that_signs_in(cx: &mut TestAppContext) {
    let (app, visual) = setup_within(
        cx,
        Fake::keeping(ORIGIN, "alice", TOKEN),
        Duration::from_millis(100),
    );
    assert!(until(visual, |visual| app
        .read_with(visual, |app, _| app.shown.is_some())));
    let talk_of = |app: &Entity<AppView>, visual: &mut VisualTestContext| {
        let shown = app.read_with(visual, |app, _| app.shown.clone()).unwrap();
        let Ok(frame) = shown.downcast::<FrameView>() else {
            panic!("the signed-in frame");
        };
        frame.read_with(visual, |frame, _| frame.talk().clone())
    };
    let place = Place {
        org: "acme".into(),
        team: "app".into(),
        talk_with: desktop_client::talk::TalkWith::new("lead").unwrap(),
    };
    talk_of(&app, visual)
        .read_with(visual, |talk, _| talk.drafts())
        .keep(&place, "alice's words, not sent");
    let bob = TokenKey::new(&NodeOrigin::new(ORIGIN).unwrap(), "bob").unwrap();
    visual.update(|window, cx| {
        app.update(cx, |app, cx| {
            app.show_sign_in(SignInScreen::Expired, window, cx);
            app.show_inbox(&bob, window, cx);
        })
    });
    let after = talk_of(&app, visual).read_with(visual, |talk, _| talk.drafts());
    assert_eq!(after.of(&place), "", "bob's box shows what alice wrote");
}
