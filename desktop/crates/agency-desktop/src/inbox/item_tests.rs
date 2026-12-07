//! The open item, drawn: what opening, going back, folding and a later read show.
use super::element_ids::row_ending;
use super::tests::{Answer, Harness, fixture, inbox, start};
use desktop_client::Error;
use desktop_words::Words;
use gpui::{TestAppContext, px, size};
use serde_json::{Value, json};

/// The fixture team, its first request carrying these posts and fields; `r-2` stays as it is.
pub(super) fn team(posts: Vec<Value>, fields: Value) -> Answer {
    let mut body = fixture("team-snapshot-local.json");
    let request = &mut body["view"]["requests"][0];
    request["thread"] = json!(posts);
    for (key, value) in fields.as_object().unwrap() {
        request[key] = value.clone();
    }
    Answer::Team(body)
}

fn post(index: usize, by: Option<&str>) -> Value {
    let mut post =
        json!({"from": "backend", "text": format!("post {index}"), "at": "2026-01-02T00:00:00Z"});
    if let Some(by) = by {
        post["by"] = json!(by);
    }
    post
}

/// The selector of the row of request `id`.
fn row(app: &mut Harness<'_>, id: &str) -> &'static str {
    let row = app
        .row_ids()
        .into_iter()
        .find(|row| row.ends_with(&row_ending(id)))
        .unwrap_or_else(|| panic!("no row for {id}"));
    Box::leak(row.into_boxed_str())
}

fn is_focused(app: &mut Harness<'_>, title: bool) -> bool {
    let view = app.view.clone();
    app.visual.update(|window, cx| {
        let view = view.read(cx);
        let handle = if title {
            &view.title_focus
        } else {
            &view.row_focus
        };
        handle.is_focused(window)
    })
}

#[gpui::test]
fn opening_a_row_shows_the_request_beside_the_list_and_focuses_its_title(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, inbox(vec!["r-1", "r-2"]));
    app.visual.run_until_parked();
    assert!(app.shows("inbox-nothing-open"));
    let first = row(&mut app, "r-1");
    app.click(first);
    assert!(app.shows("inbox-item-title"));
    assert!(!app.shows("inbox-nothing-open"));
    assert!(app.shows("inbox-first-post"));
    assert!(app.shows(first), "the list stays beside the item");
    assert!(
        !app.shows("inbox-back"),
        "side by side there is nothing to go back to"
    );
    assert!(is_focused(&mut app, true));
}

/// The line that says to open a request points at rows: beside a list being read or an empty one, the item's place is
/// blank.
#[gpui::test]
fn the_line_to_open_a_request_is_said_only_beside_rows_to_open(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, inbox(vec![]));
    assert!(app.shows("inbox-loading"));
    assert!(!app.shows("inbox-nothing-open"), "beside a list being read");
    app.visual.run_until_parked();
    assert!(app.shows("inbox-empty"));
    assert!(!app.shows("inbox-nothing-open"), "beside an empty list");
}

#[gpui::test]
fn beside_a_list_that_could_not_be_read_the_items_place_is_blank(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, Answer::Fail(Error::Transport));
    app.visual.run_until_parked();
    assert!(app.shows("inbox-unreadable"));
    assert!(!app.shows("inbox-nothing-open"));
}

#[gpui::test]
fn beside_rows_all_hidden_by_a_condition_the_items_place_is_blank(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, inbox(vec!["r-1"]));
    app.visual.run_until_parked();
    assert!(app.shows("inbox-nothing-open"), "beside a row to open");
    app.view.update(&mut *app.visual, |view, cx| {
        view.inbox = view
            .inbox
            .with_filters(view.inbox.filters().with_query("nothing like it"));
        cx.notify();
    });
    app.visual.run_until_parked();
    assert!(app.shows("inbox-no-match"));
    assert!(!app.shows("inbox-nothing-open"));
}

#[gpui::test]
fn below_the_wide_width_the_item_takes_the_lists_place_and_back_returns_to_its_row(
    cx: &mut TestAppContext,
) {
    let mut app = start(cx, Words::Japanese, inbox(vec!["r-1", "r-2"]));
    app.visual.simulate_resize(size(px(390.), px(820.)));
    app.visual.run_until_parked();
    assert!(
        !app.shows("inbox-nothing-open"),
        "narrow, nothing open is the list"
    );
    let first = row(&mut app, "r-1");
    app.click(first);
    assert!(app.shows("inbox-item-title"));
    assert!(!app.shows(first));
    assert!(is_focused(&mut app, true));
    app.click("inbox-back");
    assert!(app.shows(first));
    assert!(!app.shows("inbox-item-pane"));
    assert!(
        is_focused(&mut app, false),
        "the focus goes back to the row"
    );
}

#[gpui::test]
fn the_newest_six_posts_show_and_the_older_ones_fold(cx: &mut TestAppContext) {
    let posts = (0..8)
        .map(|index| post(index, (index == 7).then_some("alice")))
        .collect();
    let mut app = start(cx, Words::English, team(posts, json!({})));
    app.visual.run_until_parked();
    let first = row(&mut app, "r-1");
    app.click(first);
    assert!(
        app.shows("inbox-post-0-you"),
        "the owner's own newest post is theirs"
    );
    assert!(app.shows("inbox-post-5"));
    assert!(!app.shows("inbox-post-6"));
    assert!(app.shows("inbox-jump-first"));
    app.click("inbox-show-older-2");
    assert!(app.shows("inbox-post-7"));
    app.click("inbox-fold-older");
    assert!(!app.shows("inbox-post-7"));
    assert!(app.shows("inbox-show-older-2"));
}

#[gpui::test]
fn six_posts_or_fewer_have_no_fold_and_no_jump(cx: &mut TestAppContext) {
    let posts = (0..6).map(|index| post(index, None)).collect();
    let mut app = start(cx, Words::English, team(posts, json!({})));
    app.visual.run_until_parked();
    let first = row(&mut app, "r-1");
    app.click(first);
    assert!(app.shows("inbox-post-5"));
    assert!(!app.shows("inbox-jump-first"));
    assert!(!app.shows("inbox-fold-older"));
}

#[gpui::test]
fn the_jump_scrolls_to_the_first_explanation(cx: &mut TestAppContext) {
    let posts = (0..8).map(|index| post(index, None)).collect();
    // An explanation taller than the window, so that the jump to its top is not stopped by the end of the item.
    let long = (0..80)
        .map(|line| format!("line {line} of the first explanation"))
        .collect::<Vec<_>>()
        .join("\n\n");
    let mut app = start(cx, Words::English, team(posts, json!({"context": long})));
    app.visual.simulate_resize(size(px(1000.), px(400.)));
    app.visual.run_until_parked();
    let first = row(&mut app, "r-1");
    app.click(first);
    let offset = |app: &mut Harness<'_>| {
        let view = app.view.clone();
        app.visual
            .update(|_, cx| view.read(cx).item_scroll.offset().y)
    };
    assert_eq!(offset(&mut app), px(0.));
    app.click("inbox-jump-first");
    assert!(
        offset(&mut app) < px(0.),
        "the item scrolled down to the first explanation"
    );
    // The first explanation's top is at the top of the item, not the post before it: a jump one item short would
    // leave that post's height above it.
    let top = app
        .visual
        .debug_bounds("inbox-first-post")
        .expect("drawn")
        .origin
        .y;
    assert!(
        top.abs() < px(2.),
        "the first explanation starts at {top:?}"
    );
}

#[gpui::test]
fn the_document_folds_and_shows_the_text_it_was_written_in(cx: &mut TestAppContext) {
    let mut app = start(
        cx,
        Words::English,
        team(vec![], json!({"document": "# Plan\n\nShip on Friday."})),
    );
    app.visual.run_until_parked();
    let first = row(&mut app, "r-1");
    app.click(first);
    assert!(!app.shows("inbox-document"));
    app.click("inbox-read-document");
    assert!(app.shows("inbox-document"));
    app.click("inbox-read-document");
    assert!(!app.shows("inbox-document"));
}

#[gpui::test]
fn the_people_kept_waiting_are_said_and_a_relayed_request_is_not_listed(cx: &mut TestAppContext) {
    let mut answer = team(vec![], json!({"blocks": ["backend"]}));
    if let Answer::Team(body) = &mut answer {
        let mut relayed = body["view"]["requests"][1].clone();
        relayed["id"] = json!("relayed");
        body["view"]["requests"]
            .as_array_mut()
            .unwrap()
            .push(relayed);
        body["relayedFor"] = json!({"relayed": "Support seat"});
    }
    let mut app = start(cx, Words::English, answer);
    app.visual.run_until_parked();
    assert!(
        !app.row_ids()
            .iter()
            .any(|row| row.ends_with(&row_ending("relayed"))),
        "a request relayed to the owner is not one the desktop says someone else answers"
    );
    let first = row(&mut app, "r-1");
    app.click(first);
    assert!(app.shows("inbox-blocked"));
    let second = row(&mut app, "r-2");
    app.click(second);
    assert!(!app.shows("inbox-blocked"));
}

#[gpui::test]
fn the_place_tag_narrows_the_list_to_the_team_and_back(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, inbox(vec!["r-1", "r-2"]));
    app.visual.run_until_parked();
    let first = row(&mut app, "r-1");
    app.click(first);
    app.click("inbox-item-place-all");
    assert!(app.shows("inbox-item-place-only"));
    assert!(
        app.shows("inbox-result-count"),
        "the team is a condition of the list"
    );
    app.click("inbox-item-place-only");
    assert!(app.shows("inbox-item-place-all"));
    assert!(!app.shows("inbox-result-count"));
}

#[gpui::test]
fn a_held_change_opens_to_the_command_that_signs_it(cx: &mut TestAppContext) {
    let mut app = start(
        cx,
        Words::Japanese,
        Answer::Inbox {
            mine: vec![],
            roots: true,
            reply: false,
        },
    );
    app.visual.run_until_parked();
    let change = app.row_ids().into_iter().next().unwrap();
    app.click(Box::leak(change.into_boxed_str()));
    assert!(app.shows("inbox-sign-here"));
    assert!(!app.shows("inbox-copied"));
    app.click("inbox-copy");
    assert!(app.shows("inbox-copied"));
    let copied = app
        .visual
        .read_from_clipboard()
        .and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("agency root-sign"));
}

#[gpui::test]
fn a_failed_read_keeps_the_item_and_one_without_it_closes_it(cx: &mut TestAppContext) {
    let mut app = start(cx, Words::English, inbox(vec!["r-1", "r-2"]));
    app.visual.run_until_parked();
    let first = row(&mut app, "r-1");
    app.click(first);
    app.answer(Answer::Fail(Error::Rejected(503)));
    app.reread();
    app.visual.run_until_parked();
    assert!(
        app.shows("inbox-item-title"),
        "a failed read keeps the item open"
    );
    app.answer(inbox(vec!["r-2"]));
    app.reread();
    app.visual.run_until_parked();
    assert!(!app.shows("inbox-item-title"));
    assert!(app.shows("inbox-nothing-open"));
}

/// A time the node wrote that cannot be read is said with the web's word, never as written; the line that says who
/// raised the request is the word alone, and the item around it is still drawn.
#[gpui::test]
fn a_time_not_in_the_protocols_form_is_said_with_the_webs_word(cx: &mut TestAppContext) {
    let written = "2026-01-02\u{202E}Z00:00:00T";
    let mut app = start(
        cx,
        Words::English,
        team(
            vec![json!({"from": "backend", "text": "ok", "at": written})],
            json!({"createdAt": written}),
        ),
    );
    app.visual.run_until_parked();
    let first = row(&mut app, "r-1");
    app.click(first);
    assert!(app.shows("inbox-item-title"));
    assert!(app.shows("inbox-first-post"));
    let view = app.view.clone();
    let (unreadable, readable) = app.visual.update(|_, cx| {
        let view = view.read(cx);
        let unreadable: Vec<_> = ["", "x", "9999999999999999", "2026-13-45T25:00:00Z", written]
            .into_iter()
            .map(|at| (at, view.time(at), view.raised("bob", at)))
            .collect();
        let at = "2026-01-02T00:00:00Z";
        (unreadable, (view.time(at), view.raised("bob", at)))
    });
    for (at, time, raised) in unreadable {
        assert_eq!(time, "Time not known", "{at:?} drawn bare");
        assert_eq!(
            raised, "Time not known",
            "{at:?} in the line of who raised it"
        );
    }
    let (time, raised) = readable;
    assert_ne!(time, "Time not known");
    assert!(raised.contains("bob") && raised.contains(&time), "{raised}");
}
