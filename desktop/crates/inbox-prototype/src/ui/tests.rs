use super::InboxView;
use desktop_words::Words;
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use gpui_component::Root;
use inbox_model::{Inbox, Kind, ReadState, requests};

fn setup(cx: &mut TestAppContext, state: ReadState) -> (Entity<InboxView>, &mut VisualTestContext) {
    setup_inbox(cx, Inbox::new(state))
}

fn setup_inbox(
    cx: &mut TestAppContext,
    state: Inbox,
) -> (Entity<InboxView>, &mut VisualTestContext) {
    setup_in(cx, state, Words::English)
}

fn setup_in(
    cx: &mut TestAppContext,
    state: Inbox,
    words: Words,
) -> (Entity<InboxView>, &mut VisualTestContext) {
    cx.update(gpui_component::init);
    let mut view = None;
    let (_, visual) = cx.add_window_view(|window, cx| {
        let inbox = cx.new(|cx| {
            let mut view = InboxView::new(state.read.clone(), false, words, window, cx);
            view.state = state;
            view
        });
        view = Some(inbox.clone());
        Root::new(inbox, window, cx)
    });
    (view.unwrap(), visual)
}

#[gpui::test]
fn typing_search_changes_rendered_rows_and_does_not_navigate(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, ReadState::Ready(requests()));
    view.update_in(cx, |view, window, cx| {
        view.search.update(cx, |input, cx| input.focus(window, cx))
    });
    cx.simulate_input("captioning");
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |view, _| view.state.filters.query.clone()),
        "captioning"
    );
    assert!(cx.debug_bounds("request-0").is_some());
    // GPUI retains debug selectors across frames; a fresh state proves a new paint.
    assert!(cx.debug_bounds("group-questions-expanded-0").is_some());
    assert!(view.read_with(cx, |view, _| view.state.selected.is_none()));
    cx.simulate_input("j");
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, _| view.state.selected.is_none()));
    assert!(cx.debug_bounds("empty").is_some());
}

#[gpui::test]
fn clicking_group_changes_the_rendered_list(cx: &mut TestAppContext) {
    let state = Inbox::new(ReadState::Ready(requests())).toggle_group(Kind::Decision);
    let (view, cx) = setup_inbox(cx, state);
    assert!(cx.debug_bounds("request-0").is_none());
    let bounds = cx
        .debug_bounds("group-decisions-collapsed-20")
        .expect("group rendered");
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, _| view.state.expanded(Kind::Decision)));
    assert!(cx.debug_bounds("group-decisions-expanded-20").is_some());
    assert!(cx.debug_bounds("request-0").is_some());
}

#[gpui::test]
fn failed_read_renders_retry_region_instead_of_empty(cx: &mut TestAppContext) {
    let (_, cx) = setup(cx, ReadState::Failed("Sample read failed".into()));
    assert!(cx.debug_bounds("failed").is_some());
    assert!(cx.debug_bounds("empty").is_none());
    assert!(cx.debug_bounds("loading").is_none());
    assert!(cx.debug_bounds("loading-count").is_none());
}

#[gpui::test]
fn opening_a_row_removes_its_rendered_new_reply_marker(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, ReadState::Ready(requests()));
    assert!(cx.debug_bounds("new-reply-request-0").is_some());
    let bounds = cx.debug_bounds("request-0").expect("request rendered");
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |view, _| view.state.selected.clone())
            .as_deref(),
        Some("request-0")
    );
    assert!(cx.debug_bounds("acknowledged-request-0").is_some());
}

#[gpui::test]
fn acknowledged_request_has_no_new_marker_on_first_paint(cx: &mut TestAppContext) {
    let state = Inbox::new(ReadState::Ready(requests())).open("request-0");
    let (_, cx) = setup_inbox(cx, state);
    assert!(cx.debug_bounds("new-reply-request-0").is_none());
    assert!(cx.debug_bounds("acknowledged-request-0").is_some());
}

#[gpui::test]
fn row_content_stays_inside_its_clickable_bounds(cx: &mut TestAppContext) {
    let (_, cx) = setup(cx, ReadState::Ready(requests()));
    assert_rows_hold_their_content(cx);
}

#[gpui::test]
fn japanese_row_content_stays_inside_its_clickable_bounds(cx: &mut TestAppContext) {
    let state = Inbox::new(ReadState::Ready(requests()));
    let (_, cx) = setup_in(cx, state, Words::Japanese);
    assert_rows_hold_their_content(cx);
}

#[gpui::test]
fn japanese_failed_read_renders_retry_region_instead_of_empty(cx: &mut TestAppContext) {
    let state = Inbox::new(ReadState::Failed(String::new()));
    let (_, cx) = setup_in(cx, state, Words::Japanese);
    assert!(cx.debug_bounds("failed").is_some());
    assert!(cx.debug_bounds("empty").is_none());
}

#[gpui::test]
fn japanese_heading_actions_stay_inside_the_list_column(cx: &mut TestAppContext) {
    let state = Inbox::new(ReadState::Ready(requests()));
    let (_, cx) = setup_in(cx, state, Words::Japanese);
    let column = cx
        .debug_bounds("list-column")
        .expect("list column rendered");
    let actions = cx
        .debug_bounds("heading-actions")
        .expect("heading actions rendered");
    assert!(actions.right() <= column.right());
}

#[gpui::test]
fn result_count_appears_only_while_conditions_apply(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, ReadState::Ready(requests()));
    assert!(cx.debug_bounds("result-count").is_none());
    view.update_in(cx, |view, window, cx| {
        view.search.update(cx, |input, cx| input.focus(window, cx))
    });
    cx.simulate_input("captioning");
    cx.run_until_parked();
    assert!(cx.debug_bounds("result-count").is_some());
}

fn assert_rows_hold_their_content(cx: &mut VisualTestContext) {
    for (id, content_id) in [
        ("request-0", "row-content-request-0"),
        ("request-3", "row-content-request-3"),
    ] {
        let row = cx.debug_bounds(id).expect("row rendered");
        let content = cx.debug_bounds(content_id).expect("row content rendered");
        assert!(content.origin.x >= row.origin.x);
        assert!(content.right() <= row.right());
    }
}
