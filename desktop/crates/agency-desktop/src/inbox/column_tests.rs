//! From 1400 px the box to decide stands in a column beside the posts, and the bar that keeps deciding in reach is
//! not drawn: the box is never out of view there.
use super::decide_tests::{can_sign, decision_with_posts, open_first, press, stage};
use super::tests::{Harness, start};
use desktop_decide::Stage;
use desktop_words::Words;
use gpui::{TestAppContext, px, size};

fn opened_at(cx: &mut TestAppContext, width: f32, height: f32) -> Harness<'_> {
    let mut app = start(cx, Words::English, decision_with_posts("one", 30));
    can_sign(&mut app);
    app.visual.simulate_resize(size(px(width), px(height)));
    app.visual.run_until_parked();
    open_first(&mut app);
    app
}

#[gpui::test]
fn from_1400_px_the_box_is_a_column_beside_the_posts_and_no_bar_is_drawn(cx: &mut TestAppContext) {
    let mut app = opened_at(cx, 1560., 320.);
    let column = app.bounds("inbox-act").expect("the column is drawn");
    let item = app.bounds("inbox-item").expect("the posts are drawn");
    let decide = app.bounds("decide-box").expect("the box is in the column");
    assert_eq!(column.size.width, px(390.));
    assert!(
        item.right() <= column.left(),
        "the posts end where the column begins"
    );
    assert!(decide.left() >= column.left() && decide.right() <= column.right());
    assert!(!app.shows("decide-bar"));
}

#[gpui::test]
fn the_column_does_not_scroll_with_the_posts_so_the_bar_is_never_needed(cx: &mut TestAppContext) {
    let mut app = opened_at(cx, 1560., 320.);
    let view = app.view.clone();
    app.visual.update(|_, cx| {
        view.read(cx)
            .item_scroll
            .set_offset(gpui::point(px(0.), px(-100_000.)));
    });
    for _ in 0..2 {
        app.view.update(&mut *app.visual, |_, cx| cx.notify());
        app.visual.run_until_parked();
    }
    assert!(!app.shows("decide-bar"));
    let before = app.bounds("decide-box").expect("the box stays in view");
    assert!(before.top() >= px(0.));
}

#[gpui::test]
fn below_1400_px_the_box_is_among_the_posts(cx: &mut TestAppContext) {
    let mut app = opened_at(cx, 1399., 820.);
    assert!(!app.shows("inbox-act"));
    assert!(app.shows("decide-box"));
}

#[gpui::test]
fn a_sheet_open_when_the_window_grows_to_the_columns_width_closes(cx: &mut TestAppContext) {
    let mut app = opened_at(cx, 1000., 320.);
    press(&mut app, "1");
    let view = app.view.clone();
    app.visual.update(|window, cx| {
        view.update(cx, |view, cx| view.open_sheet(window, cx));
    });
    assert!(app.shows("decide-sheet"));
    app.visual.simulate_resize(size(px(1560.), px(820.)));
    app.visual.run_until_parked();
    assert!(!app.shows("decide-sheet"));
    assert!(app.shows("inbox-act") && matches!(stage(&mut app), Stage::Reviewing { .. }));
}

#[gpui::test]
fn the_held_note_wraps_inside_the_box_where_it_is_narrow(cx: &mut TestAppContext) {
    for width in [320., 1560.] {
        let mut app = opened_at(cx, width, 800.);
        app.click("decide-option-1");
        app.answer(super::decide_tests::decision("two"));
        app.reread();
        app.visual.run_until_parked();
        let note = app.bounds("decide-held").expect("the held note is drawn");
        let text = app
            .bounds("decide-held-text")
            .expect("its sentence is drawn");
        assert!(
            text.right() <= note.right(),
            "at {width} px the sentence ends inside the note: {text:?} in {note:?}"
        );
        assert!(
            text.right() <= px(width),
            "at {width} px the sentence ends inside the window: {text:?}"
        );
    }
}
