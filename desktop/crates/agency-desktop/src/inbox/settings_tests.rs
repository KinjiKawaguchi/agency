//! The setting for the confirmation, drawn: "do not ask again" in the confirmation, the switch that turns it back on,
//! and that a changed explanation the person has read is confirmed whatever the setting says.
use super::decide_tests::{
    Rig, can_sign, decision, focus_note, logged_for, open_first, press, stage,
};
use super::tests::{Harness, start};
use crate::preferences::Preferences;
use desktop_decide::{Confirmation, Stage};
use desktop_words::Words;
use gpui::TestAppContext;
use std::io;
use std::sync::{Arc, Mutex};

/// Remembers every value it was given, in order.
#[derive(Default)]
struct Kept(Mutex<Vec<Confirmation>>);

impl Preferences for Kept {
    fn confirmation(&self) -> Confirmation {
        self.0
            .lock()
            .unwrap()
            .last()
            .copied()
            .unwrap_or(Confirmation::Ask)
    }

    fn set_confirmation(&self, confirmation: Confirmation) -> io::Result<()> {
        self.0.lock().unwrap().push(confirmation);
        Ok(())
    }
}

fn ready(cx: &mut TestAppContext) -> (Harness<'_>, Rig, Arc<Kept>) {
    let mut app = start(cx, Words::English, decision("one"));
    let rig = can_sign(&mut app);
    let kept = Arc::new(Kept::default());
    let preferences: Arc<dyn Preferences> = kept.clone();
    app.view.update(&mut *app.visual, |view, _| {
        view.use_preferences(preferences)
    });
    open_first(&mut app);
    (app, rig, kept)
}

fn decide_with_note(app: &mut Harness<'_>, note: &str) {
    press(app, "1");
    focus_note(app);
    app.visual.simulate_input(note);
    app.visual.run_until_parked();
    press(app, "ctrl-enter");
}

fn signed(rig: &Rig) -> usize {
    rig.node.lock().unwrap().taken.len()
}

fn setting(app: &mut Harness<'_>) -> Confirmation {
    app.view
        .read_with(&*app.visual, |view, _| view.confirmation)
}

#[gpui::test]
fn do_not_ask_again_is_kept_when_the_decision_is_sent_and_the_next_goes_straight_out(
    cx: &mut TestAppContext,
) {
    let (mut app, rig, kept) = ready(cx);
    decide_with_note(&mut app, "because");
    assert!(app.shows("confirm-skip"), "the confirmation offers it");
    app.click("confirm-skip");
    assert_eq!(
        setting(&mut app),
        Confirmation::Ask,
        "not before it is sent"
    );
    app.click("confirm-send");
    app.visual.run_until_parked();
    assert_eq!(signed(&rig), 1);
    assert_eq!(setting(&mut app), Confirmation::Skip);
    assert_eq!(*kept.0.lock().unwrap(), vec![Confirmation::Skip]);

    // The team refused it, so the request is there to be decided again.
    let sent = String::from(rig.node.lock().unwrap().taken[0].body.id.clone());
    app.answer(logged_for(
        &sent,
        serde_json::json!({"kind": "refused", "message": "no request waits"}),
    ));
    app.reread();
    app.visual.run_until_parked();
    open_first(&mut app);
    decide_with_note(&mut app, "");
    app.visual.run_until_parked();
    assert!(!app.shows("confirm-sheet"), "no confirmation is shown");
    assert_eq!(signed(&rig), 2, "the decision was signed and sent at once");
}

#[gpui::test]
fn a_cancel_keeps_the_setting_and_forgets_the_check(cx: &mut TestAppContext) {
    let (mut app, rig, kept) = ready(cx);
    decide_with_note(&mut app, "");
    app.click("confirm-skip");
    app.click("confirm-cancel");
    assert_eq!(setting(&mut app), Confirmation::Ask);
    assert!(kept.0.lock().unwrap().is_empty(), "nothing is kept");
    assert_eq!(signed(&rig), 0);
    press(&mut app, "ctrl-enter");
    assert!(app.shows("confirm-sheet"));
    app.click("confirm-send");
    app.visual.run_until_parked();
    assert_eq!(
        setting(&mut app),
        Confirmation::Ask,
        "the check of the cancelled confirmation does not come back"
    );
}

#[gpui::test]
fn the_switch_in_the_settings_turns_the_confirmation_off_and_back_on(cx: &mut TestAppContext) {
    let (mut app, rig, kept) = ready(cx);
    app.click("inbox-settings");
    assert!(app.shows("settings-sheet") && app.shows("settings-note"));
    app.click("settings-confirm");
    assert_eq!(setting(&mut app), Confirmation::Skip);
    app.click("settings-confirm");
    assert_eq!(setting(&mut app), Confirmation::Ask);
    assert_eq!(
        *kept.0.lock().unwrap(),
        vec![Confirmation::Skip, Confirmation::Ask]
    );
    press(&mut app, "escape");
    assert!(!app.shows("settings-sheet"));
    decide_with_note(&mut app, "");
    assert!(app.shows("confirm-sheet"), "asked again");
    assert_eq!(signed(&rig), 0);
}

#[gpui::test]
fn with_the_confirmation_off_a_send_goes_straight_to_the_key(cx: &mut TestAppContext) {
    let (mut app, rig, _kept) = ready(cx);
    app.click("inbox-settings");
    app.click("settings-confirm");
    press(&mut app, "escape");
    decide_with_note(&mut app, "because");
    app.visual.run_until_parked();
    assert!(matches!(stage(&mut app), Stage::Sent { .. }));
    assert_eq!(signed(&rig), 1);
    assert_eq!(rig.key.lock().unwrap().asked, 1);
}

#[gpui::test]
fn a_changed_explanation_that_was_read_is_confirmed_whatever_the_setting_says(
    cx: &mut TestAppContext,
) {
    let (mut app, rig, _kept) = ready(cx);
    app.click("inbox-settings");
    app.click("settings-confirm");
    press(&mut app, "escape");
    press(&mut app, "1");
    app.answer(decision("two"));
    app.reread();
    app.visual.run_until_parked();
    assert_eq!(stage(&mut app), Stage::Held);
    app.click("decide-held-read");
    press(&mut app, "ctrl-enter");
    assert!(matches!(stage(&mut app), Stage::Confirming(_)));
    assert!(app.shows("confirm-sheet"));
    assert_eq!(signed(&rig), 0);
}

#[gpui::test]
fn the_note_of_the_switch_keeps_its_own_lines_above_the_hint_where_it_is_narrow(
    cx: &mut TestAppContext,
) {
    for words in [Words::English, Words::Japanese] {
        let mut app = start(cx, words, decision("one"));
        can_sign(&mut app);
        app.visual
            .simulate_resize(gpui::size(gpui::px(320.), gpui::px(800.)));
        app.visual.run_until_parked();
        app.click("inbox-settings");
        let note = app.bounds("settings-note").expect("the note is drawn");
        let hint = app.bounds("settings-hint").expect("the hint is drawn");
        assert!(
            note.bottom() <= hint.top(),
            "the note ends above the hint: {note:?} over {hint:?}"
        );
        assert!(
            note.size.height > gpui::px(18.),
            "at 320 px the note takes more than a line, which is what the test is about: {note:?}"
        );
    }
}

#[gpui::test]
fn the_note_of_the_switch_takes_the_whole_width_right_of_the_switch(cx: &mut TestAppContext) {
    let (mut app, _rig, _kept) = ready(cx);
    app.click("inbox-settings");
    let card = app.bounds("settings-sheet").expect("the sheet is drawn");
    let note = app.bounds("settings-note").expect("the note is drawn");
    // The card has a 1 px border and 16 px of padding: a note that is measured to its own text and not to the row ends short of it.
    assert_eq!(
        note.right(),
        card.right() - gpui::px(17.),
        "the note reaches the card's inner edge: {note:?} in {card:?}"
    );
}
