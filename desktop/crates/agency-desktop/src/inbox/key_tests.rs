//! Moving the open request with j and k, and the layout at each width, drawn.
use super::tests::{Answer, Harness, fixture, inbox, start};
use desktop_inbox::ItemKey;
use desktop_words::Words;
use gpui::{Focusable, TestAppContext, px, size};
use serde_json::json;

/// The fixture viewer's team with decisions `d-1`, `d-2` and question `q-1`, listed by the node interleaved.
fn mixed() -> Answer {
    let mut team = fixture("team-snapshot-local.json");
    let source = team["view"]["requests"][0].clone();
    let request = |id: &str, kind: &str| {
        let mut request = source.clone();
        request["id"] = json!(id);
        request["title"] = json!(id);
        request["kind"] = json!(kind);
        request
    };
    team["view"]["requests"] = json!([
        request("d-1", "decision"),
        request("q-1", "question"),
        request("d-2", "decision"),
    ]);
    team["mine"] = json!(["d-1", "q-1", "d-2"]);
    Answer::Team(team)
}

/// The id of the open request, if one is open.
fn open(app: &mut Harness<'_>) -> Option<String> {
    app.view.read_with(&*app.visual, |view, _| {
        view.inbox.selected().map(|row| match &row.key {
            ItemKey::Request { request, .. } => request.clone(),
            ItemKey::RootChange { change, .. } => change.clone(),
        })
    })
}

fn press(app: &mut Harness<'_>, keys: &str) {
    app.visual.simulate_keystrokes(keys);
    app.visual.run_until_parked();
}

#[gpui::test]
fn j_and_k_open_the_requests_in_the_lists_order_and_stop_at_the_ends(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, mixed());
    app.visual.run_until_parked();
    assert_eq!(open(&mut app), None);
    press(&mut app, "j");
    assert_eq!(
        open(&mut app).as_deref(),
        Some("d-1"),
        "the first step opens the first"
    );
    press(&mut app, "j");
    assert_eq!(
        open(&mut app).as_deref(),
        Some("q-1"),
        "a question and a decision are one list"
    );
    press(&mut app, "j");
    assert_eq!(open(&mut app).as_deref(), Some("d-2"));
    press(&mut app, "j");
    assert_eq!(
        open(&mut app).as_deref(),
        Some("d-2"),
        "a step stops at the end"
    );
    press(&mut app, "k k k k");
    assert_eq!(open(&mut app).as_deref(), Some("d-1"), "and at the start");
    assert!(app.shows("inbox-item-title"));
}

#[gpui::test]
fn a_key_with_a_modifier_or_typed_in_the_search_moves_nothing(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, mixed());
    app.visual.run_until_parked();
    press(&mut app, "ctrl-j alt-j shift-j ctrl-k");
    assert_eq!(open(&mut app), None, "a key with a modifier");
    let search = app
        .view
        .read_with(&*app.visual, |view, _| view.search.clone());
    app.visual
        .update(|window, cx| window.focus(&search.read(cx).focus_handle(cx)));
    press(&mut app, "j k");
    assert_eq!(open(&mut app), None, "a key typed in the search");
}

#[gpui::test]
fn the_keys_still_move_after_the_open_request_leaves_the_list(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, inbox(vec!["r-1", "r-2"]));
    app.visual.run_until_parked();
    press(&mut app, "j");
    assert_eq!(open(&mut app).as_deref(), Some("r-1"));
    app.answer(inbox(vec!["r-2"]));
    app.reread();
    app.visual.run_until_parked();
    assert_eq!(
        open(&mut app),
        None,
        "the request the node no longer lists closed"
    );
    press(&mut app, "j");
    assert_eq!(open(&mut app).as_deref(), Some("r-2"));
}

#[gpui::test]
fn below_the_wide_width_a_step_opens_the_request_in_the_lists_place(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::Japanese, mixed());
    app.visual.simulate_resize(size(px(390.), px(820.)));
    app.visual.run_until_parked();
    assert!(
        !app.shows("inbox-item-pane"),
        "narrow, nothing open is the list"
    );
    press(&mut app, "k");
    assert_eq!(
        open(&mut app).as_deref(),
        Some("d-1"),
        "either key opens the first"
    );
    assert!(app.shows("inbox-item-pane"));
    press(&mut app, "j");
    assert_eq!(open(&mut app).as_deref(), Some("q-1"));
    assert!(app.shows("inbox-item-title"));
    app.click("inbox-back");
    app.answer(inbox(vec!["r-2"]));
    app.reread();
    app.visual.run_until_parked();
    assert_eq!(
        open(&mut app),
        None,
        "the row gone back to is no longer listed"
    );
    press(&mut app, "j");
    assert_eq!(
        open(&mut app).as_deref(),
        Some("r-2"),
        "the keys still reach the list"
    );
}

#[gpui::test]
fn the_wide_layout_holds_up_to_the_widest_capture(cx: &mut TestAppContext) {
    let app = start(cx, Words::English, mixed());
    for (width, item) in [(1000., 660.), (1300., 860.), (1560., 1200.)] {
        app.visual.simulate_resize(size(px(width), px(820.)));
        app.visual.run_until_parked();
        let bounds = app
            .visual
            .debug_bounds("inbox-item-pane")
            .expect("the item's place is beside the list");
        assert_eq!(
            bounds.size.width,
            px(item),
            "at {width} px: a list beside the item, in a page at most 1760 px wide from 1400 px"
        );
    }
}

#[gpui::test]
fn the_search_takes_no_more_than_160_characters(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, mixed());
    app.visual.run_until_parked();
    let search = app
        .view
        .read_with(&*app.visual, |view, _| view.search.clone());
    app.visual
        .update(|window, cx| window.focus(&search.read(cx).focus_handle(cx)));
    // The words in the box itself: the filter takes no more than 160 of them whatever the box holds.
    let typed = |app: &mut super::tests::Harness<'_>| {
        search.read_with(&*app.visual, |input, _| input.value().chars().count())
    };
    app.visual.simulate_input(&"a".repeat(159));
    assert_eq!(typed(&mut app), 159);
    app.visual.simulate_input("a");
    assert_eq!(typed(&mut app), 160, "the last one it takes");
    app.visual.simulate_input("a");
    assert_eq!(typed(&mut app), 160, "one more is not taken");
}
