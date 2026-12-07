//! The bar that keeps deciding in reach while the box is out of view, and the sheet it opens, drawn: when the bar is
//! there, what it does, and that nothing of the page runs under the sheet.
use super::decide_tests::{
    can_sign, decision, decision_with_posts, draft, open_first, press, stage,
};
use super::tests::{Answer, Harness, start};
use desktop_decide::Stage;
use desktop_words::Words;
use gpui::{Modifiers, TestAppContext, point, px, size};

/// Posts enough that the box scrolls out of a short window.
const POSTS: usize = 30;

/// Presses where the selector is as the state is now drawn: the window's own record keeps where a selector was drawn
/// once, which after a sheet opens is where the page's box was.
fn tap(app: &mut Harness<'_>, selector: &'static str) {
    let bounds = app.bounds(selector).expect(selector);
    app.visual
        .simulate_click(bounds.center(), Modifiers::default());
    app.visual.run_until_parked();
}

fn short_window(app: &mut Harness<'_>) {
    app.visual.simulate_resize(size(px(1000.), px(320.)));
    app.visual.run_until_parked();
}

/// Scrolls the open item, and draws until the bar has been told where the box went.
fn scroll_to(app: &mut Harness<'_>, y: f32) {
    let view = app.view.clone();
    app.visual.update(|_, cx| {
        view.read(cx).item_scroll.set_offset(point(px(0.), px(y)));
    });
    for _ in 0..2 {
        app.view.update(&mut *app.visual, |_, cx| cx.notify());
        app.visual.run_until_parked();
    }
}

/// The fixture team: its first request a decision with many posts, and `r-2` a question after it.
fn two_requests() -> Answer {
    decision_with_posts("one", POSTS)
}

fn opened_apart(cx: &mut TestAppContext) -> Harness<'_> {
    let mut app = start(cx, Words::English, two_requests());
    can_sign(&mut app);
    short_window(&mut app);
    open_first(&mut app);
    app
}

#[gpui::test]
fn the_bar_is_drawn_only_while_the_box_is_out_of_view(cx: &mut TestAppContext) {
    let mut app = opened_apart(cx);
    assert!(!app.shows("decide-bar"), "the box is in view");
    scroll_to(&mut app, -100_000.);
    assert!(
        app.shows("decide-bar"),
        "read far down, the box is out of view"
    );
    scroll_to(&mut app, 0.);
    assert!(!app.shows("decide-bar"));
}

#[gpui::test]
fn before_an_option_is_picked_the_bar_opens_the_box_and_the_sheet_holds_it(
    cx: &mut TestAppContext,
) {
    let mut app = opened_apart(cx);
    scroll_to(&mut app, -100_000.);
    assert!(app.shows("decide-bar-open") && !app.shows("decide-bar-primary"));
    tap(&mut app, "decide-bar-open");
    assert!(app.shows("decide-sheet") && app.shows("decide-box"));
    assert!(!app.shows("decide-bar"), "the sheet has the box, so no bar");
    tap(&mut app, "decide-sheet-close");
    assert!(!app.shows("decide-sheet"));
}

#[gpui::test]
fn once_an_option_is_picked_the_bar_decides_at_once_and_a_second_button_opens_the_box(
    cx: &mut TestAppContext,
) {
    let mut app = opened_apart(cx);
    press(&mut app, "1");
    scroll_to(&mut app, -100_000.);
    assert!(app.shows("decide-bar-primary") && app.shows("decide-bar-comment"));
    assert!(!app.shows("decide-bar-open"));
    tap(&mut app, "decide-bar-comment");
    assert!(app.shows("decide-sheet"));
    tap(&mut app, "decide-sheet-close");
    tap(&mut app, "decide-bar-primary");
    assert!(matches!(stage(&mut app), Stage::Confirming(_)));
    assert!(!app.shows("decide-sheet"));
}

#[gpui::test]
fn where_no_key_can_sign_the_bar_only_opens_the_box_which_says_why(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, two_requests());
    short_window(&mut app);
    open_first(&mut app);
    press(&mut app, "1");
    scroll_to(&mut app, -100_000.);
    assert!(app.shows("decide-bar-open") && !app.shows("decide-bar-primary"));
    tap(&mut app, "decide-bar-open");
    assert!(app.shows("decide-sheet") && app.shows("decide-unavailable"));
}

#[gpui::test]
fn under_the_sheet_the_page_does_not_run(cx: &mut TestAppContext) {
    let mut app = opened_apart(cx);
    scroll_to(&mut app, -100_000.);
    tap(&mut app, "decide-bar-open");
    let opened = |app: &mut Harness<'_>| {
        app.view.read_with(&*app.visual, |view, _| {
            view.inbox.selected().map(|row| row.key.clone())
        })
    };
    let first = opened(&mut app);
    let view = app.view.clone();
    app.visual.update(|window, cx| {
        let page = view.read(cx).focus.clone();
        window.focus(&page);
    });
    press(&mut app, "j");
    assert_eq!(opened(&mut app), first, "j opens nothing under a sheet");
    let selected = |app: &mut Harness<'_>| {
        app.view.read_with(&*app.visual, |view, _| {
            view.inbox.selected().map(|row| row.key.clone())
        })
    };
    let before = selected(&mut app);
    let row = app.row_ids().into_iter().nth(1).expect("a second row");
    let row: &'static str = Box::leak(row.into_boxed_str());
    let bounds = app.visual.debug_bounds(row).expect("the row is drawn");
    app.visual
        .simulate_click(bounds.center(), Modifiers::default());
    app.visual.run_until_parked();
    assert_eq!(
        selected(&mut app),
        before,
        "a click on the page reaches only the sheet"
    );
    assert!(
        app.shows("decide-sheet"),
        "a click on the row is no click outside the sheet"
    );
}

#[gpui::test]
fn a_number_still_picks_in_the_sheet_and_escape_or_a_press_outside_closes_it(
    cx: &mut TestAppContext,
) {
    let mut app = opened_apart(cx);
    scroll_to(&mut app, -100_000.);
    tap(&mut app, "decide-bar-open");
    press(&mut app, "escape");
    assert!(!app.shows("decide-sheet"), "escape closes");
    tap(&mut app, "decide-bar-open");
    tap(&mut app, "decide-option-2");
    assert_eq!(draft(&mut app).choice.as_deref(), Some("b"));
    assert!(
        app.shows("decide-sheet"),
        "a press inside the sheet keeps it"
    );
    let backdrop = app.visual.debug_bounds("decide-sheet-backdrop").unwrap();
    app.visual.simulate_click(
        backdrop.origin + point(px(2.), px(2.)),
        Modifiers::default(),
    );
    app.visual.run_until_parked();
    assert!(!app.shows("decide-sheet"), "a press outside closes");
    assert_eq!(
        draft(&mut app).choice.as_deref(),
        Some("b"),
        "and keeps what was picked"
    );
}

#[gpui::test]
fn a_rewritten_explanation_closes_the_sheet(cx: &mut TestAppContext) {
    let mut app = opened_apart(cx);
    scroll_to(&mut app, -100_000.);
    tap(&mut app, "decide-bar-open");
    assert!(app.shows("decide-sheet"));
    app.answer(decision_with_posts("two", POSTS));
    app.reread();
    app.visual.run_until_parked();
    assert!(!app.shows("decide-sheet"));
    assert_eq!(stage(&mut app), Stage::Held);
    let _ = decision("");
}

#[gpui::test]
fn sending_from_the_sheet_closes_it(cx: &mut TestAppContext) {
    let mut app = opened_apart(cx);
    press(&mut app, "1");
    scroll_to(&mut app, -100_000.);
    tap(&mut app, "decide-bar-comment");
    assert!(app.shows("decide-sheet"));
    press(&mut app, "ctrl-enter");
    assert!(matches!(stage(&mut app), Stage::Confirming(_)));
    assert!(!app.shows("decide-sheet"));
}
