//! Where the open request is decided: the reason there is no box where no key can sign, a request that is only read,
//! and the box kept through a read.
use super::element_ids::row_ending;
use super::item_tests::team;
use super::tests::{Harness, inbox, start};
use desktop_decide::{Draft, Stage};
use desktop_inbox::ItemKey;
use desktop_words::Words;
use gpui::TestAppContext;
use serde_json::json;

fn open_first(app: &mut Harness<'_>) {
    app.visual.run_until_parked();
    let row = app
        .row_ids()
        .into_iter()
        .find(|row| row.ends_with(&row_ending("r-1")))
        .expect("a row for r-1");
    app.click(Box::leak(row.into_boxed_str()));
}

fn first_key(app: &mut Harness<'_>) -> ItemKey {
    app.view.read_with(&*app.visual, |view, _| {
        view.inbox.visible().unwrap()[0].key.clone()
    })
}

#[gpui::test]
fn with_no_key_that_can_sign_the_request_says_why_instead_of_showing_a_box(
    cx: &mut TestAppContext,
) {
    for words in [Words::English, Words::Japanese] {
        let mut app = start(cx, words, inbox(vec!["r-1"]));
        open_first(&mut app);
        assert!(app.shows("decide-unavailable"));
    }
}

#[gpui::test]
fn a_request_that_is_only_read_has_no_place_to_decide(cx: &mut TestAppContext) {
    let answer = team(
        vec![],
        json!({"answerWith": {"kind": "message", "target": "x"}}),
    );
    let mut app = start(cx, Words::English, answer);
    open_first(&mut app);
    assert!(app.shows("inbox-item-title"));
    assert!(!app.shows("decide-unavailable"));
}

#[gpui::test]
fn opening_a_request_gives_it_a_box_that_a_read_keeps_with_what_was_written(
    cx: &mut TestAppContext,
) {
    let mut app = start(cx, Words::English, inbox(vec!["r-1"]));
    app.visual.run_until_parked();
    let key = first_key(&mut app);
    let has_box = |app: &mut Harness<'_>| {
        app.view
            .read_with(&*app.visual, |view, _| view.decisions.get(&key).is_some())
    };
    assert!(!has_box(&mut app), "nothing is opened yet");
    open_first(&mut app);
    assert!(has_box(&mut app));
    app.view.update(&mut *app.visual, |view, _| {
        view.decisions = view.decisions.step(&key, |deciding| {
            deciding.edit(Draft {
                choice: None,
                text: "kept".to_owned(),
            })
        });
    });
    app.reread();
    app.visual.run_until_parked();
    let (draft, stage) = app.view.read_with(&*app.visual, |view, _| {
        let deciding = view.decisions.get(&key).unwrap();
        (deciding.draft().clone(), deciding.stage().clone())
    });
    assert_eq!(draft.text, "kept");
    assert_eq!(stage, Stage::Reviewing { notice: None });
}

#[gpui::test]
fn a_read_that_no_longer_lists_a_request_drops_its_box(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, inbox(vec!["r-1"]));
    app.visual.run_until_parked();
    let key = first_key(&mut app);
    open_first(&mut app);
    app.answer(inbox(vec![]));
    app.reread();
    app.visual.run_until_parked();
    let has_box = app
        .view
        .read_with(&*app.visual, |view, _| view.decisions.get(&key).is_some());
    assert!(!has_box);
}
