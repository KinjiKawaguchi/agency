//! A request's explanation, drawn: every kind of part in the author's order, in place of the context, and the parts
//! laid out by width as the web lays them out.
use super::element_ids::row_ending;
use super::tests::{Answer, Harness, fixture, start};
use desktop_words::Words;
use gpui::{Modifiers, TestAppContext, point, px, size};
use serde_json::{Value, json};

const CONTEXT: &str = "Pick a plan. The trial ends on Friday.";

/// The fixture team, its first request carrying this explanation and a context, from a node that lists
/// `richRequests` when `is_rich`.
fn team(explanation: Value, is_rich: bool) -> Answer {
    let mut body = fixture("team-snapshot-local.json");
    let request = &mut body["view"]["requests"][0];
    request["context"] = json!(CONTEXT);
    request["explanation"] = explanation;
    if is_rich {
        Answer::RichTeam(body)
    } else {
        Answer::Team(body)
    }
}

fn explanation(parts: Value) -> Value {
    json!({
        "summary": "Pick a plan",
        "background": {"about": "The plan for May", "whyNow": "The trial ends", "ifNobodyDecides": "",
                       "terms": [{"term": "Seat", "meaning": "One person"}]},
        "parts": parts,
    })
}

fn every_part() -> Value {
    json!([
        {"type": "text", "title": "Plans", "text": "Two plans\nare left"},
        {"type": "delta", "rows": [{"label": "Cost", "from": "$4", "to": "$6", "effect": "worse"}]},
        {"type": "table", "columns": ["", "A", "B"], "rows": [["Seats", "5", "10"]], "recommended": 2},
        {"type": "bars", "unit": "%", "max": 100, "items": [{"label": "A", "value": 74}, {"label": "B", "value": 25}]},
        {"type": "checklist", "items": [{"text": "Budget", "done": true}, {"text": "Legal"}]},
        {"type": "mock", "title": "New page", "html": "<p>page</p>", "fallback": "A page with two buttons"},
        {"type": "caution", "text": "Prices may change"},
        {"type": "source", "text": "The vendor's list"},
    ])
}

/// Opens the first request in a window of this size, tall enough that the whole explanation is drawn.
fn open(cx: &mut TestAppContext, answer: Answer, width: f32) -> Harness<'_> {
    let mut app = start(cx, Words::English, answer);
    app.visual.simulate_resize(size(px(width), px(3000.)));
    app.visual.run_until_parked();
    let row = app
        .row_ids()
        .into_iter()
        .find(|row| row.ends_with(&row_ending("r-1")))
        .expect("a row for r-1");
    app.click(Box::leak(row.into_boxed_str()));
    app
}

#[gpui::test]
fn every_part_is_drawn_in_the_authors_order_in_place_of_the_context(cx: &mut TestAppContext) {
    let mut app = open(cx, team(explanation(every_part()), true), 1560.);
    assert!(app.shows("inbox-explanation"));
    assert!(
        !app.shows("inbox-context"),
        "the explanation takes its place"
    );
    assert!(app.shows("inbox-exp-summary"));
    assert!(app.shows("inbox-exp-background"));
    let parts = [
        "inbox-exp-0-text",
        "inbox-exp-1-delta",
        "inbox-exp-2-table",
        "inbox-exp-3-bars",
        "inbox-exp-4-checklist",
        "inbox-exp-5-mock",
        "inbox-exp-6-caution",
        "inbox-exp-7-source",
    ];
    let places: Vec<_> = parts
        .iter()
        .map(|part| {
            app.bounds(part)
                .unwrap_or_else(|| panic!("{part} is drawn"))
        })
        .collect();
    for (before, after) in places.iter().zip(&places[1..]) {
        assert!(
            (before.origin.y, before.origin.x) < (after.origin.y, after.origin.x),
            "the parts come in the author's order"
        );
    }
    assert!(
        app.shows("inbox-exp-2-pick"),
        "the recommended column says it is the author's pick"
    );
    let pick = app.bounds("inbox-exp-2-pick").unwrap();
    let column = app.bounds("inbox-exp-2-column-2").unwrap();
    assert!(column.contains(&pick.center()), "under the column it marks");
}

#[gpui::test]
fn a_request_without_an_explanation_shows_its_context(cx: &mut TestAppContext) {
    let mut app = open(cx, team(Value::Null, true), 1560.);
    assert!(app.shows("inbox-context"));
    assert!(!app.shows("inbox-explanation"));
}

#[gpui::test]
fn a_node_that_does_not_list_rich_requests_gives_the_context(cx: &mut TestAppContext) {
    let mut app = open(cx, team(explanation(every_part()), false), 1560.);
    assert!(app.shows("inbox-context"));
    assert!(!app.shows("inbox-explanation"));
}

/// Two small parts share a row where both fit, and stand one above the other where they do not; a small part alone
/// between wide ones takes the whole width.
#[gpui::test]
fn small_parts_share_a_row_only_where_two_fit(cx: &mut TestAppContext) {
    let parts = json!([
        {"type": "text", "text": "First"},
        {"type": "delta", "rows": [{"label": "Cost", "from": "$4", "to": "$6"}]},
        {"type": "bars", "items": [{"label": "A", "value": 1}]},
        {"type": "text", "text": "Between"},
        {"type": "checklist", "items": [{"text": "Alone"}]},
        {"type": "source", "text": "Last"},
    ]);
    let mut app = open(cx, team(explanation(parts), true), 1560.);
    for (width, is_side_by_side) in [(1560., true), (1000., true), (390., false)] {
        app.visual.simulate_resize(size(px(width), px(3000.)));
        app.visual.run_until_parked();
        let delta = app.bounds("inbox-exp-1-delta").unwrap();
        let bars = app.bounds("inbox-exp-2-bars").unwrap();
        assert_eq!(
            delta.origin.y == bars.origin.y,
            is_side_by_side,
            "two small parts at {width} px"
        );
        let first = app.bounds("inbox-exp-0-text").unwrap();
        assert!(
            first.origin.y < delta.origin.y,
            "a text takes a row of its own at {width} px"
        );
        let text = app.bounds("inbox-exp-3-text").unwrap();
        let alone = app.bounds("inbox-exp-4-checklist").unwrap();
        assert_eq!(
            alone.size.width, text.size.width,
            "a small part alone at {width} px"
        );
    }
}

#[gpui::test]
fn a_bar_is_filled_as_far_as_its_value_goes(cx: &mut TestAppContext) {
    let mut app = open(cx, team(explanation(every_part()), true), 1560.);
    for (position, fill) in [(0, 0.74), (1, 0.25)] {
        let track = app
            .bounds(Box::leak(
                format!("inbox-exp-3-track-{position}").into_boxed_str(),
            ))
            .unwrap();
        let filled = app
            .bounds(Box::leak(
                format!("inbox-exp-3-fill-{position}").into_boxed_str(),
            ))
            .unwrap();
        let ratio = f32::from(filled.size.width) / f32::from(track.size.width);
        assert!(
            (ratio - fill).abs() < 0.02,
            "bar {position} is filled {ratio}, not {fill}"
        );
    }
}

/// An address in every free text of an explanation, and in the labels of a change and of bars and in a mock.
fn linked_everywhere() -> Value {
    let at = "see https://example.com/x";
    json!({
        "summary": at,
        "background": {"about": at, "whyNow": at, "ifNobodyDecides": at, "terms": [{"term": at, "meaning": at}]},
        "parts": [
            {"type": "text", "title": at, "text": at},
            {"type": "table", "columns": ["", at], "rows": [[at, at]]},
            {"type": "checklist", "items": [{"text": at}]},
            {"type": "caution", "text": at},
            {"type": "source", "text": at},
            {"type": "mock", "title": at, "html": "<a href=\"https://example.com/x\">x</a>", "fallback": "https://example.com/mock"},
            {"type": "delta", "rows": [{"label": at, "from": "$4", "to": "$6"}]},
            {"type": "bars", "items": [{"label": at, "value": 1}]},
        ],
    })
}

/// Clicks just inside the top-left corner of what the selector names, where the first words of a text are drawn.
fn click_first_words(app: &mut Harness<'_>, selector: &'static str) {
    let bounds = app.visual.debug_bounds(selector).expect(selector);
    app.visual
        .simulate_click(bounds.origin + point(px(3.), px(3.)), Modifiers::default());
    app.visual.run_until_parked();
}

/// agency#2307: the web addresses in the summary, the background, the terms, a part's title, a text, a table's
/// columns and cells, a checklist, a caution and a source are links, as the web makes them.
#[gpui::test]
fn every_free_text_of_an_explanation_makes_its_addresses_links(cx: &mut TestAppContext) {
    let mut app = open(cx, team(linked_everywhere(), true), 1560.);
    for selector in [
        "inbox-exp-summary-link",
        "inbox-exp-background-0-link",
        "inbox-exp-background-1-link",
        "inbox-exp-background-2-link",
        "inbox-exp-term-0-link",
        "inbox-exp-meaning-0-link",
        "inbox-exp-0-title-link",
        "inbox-exp-0-text-link",
        "inbox-exp-1-column-name-1-link",
        "inbox-exp-1-cell-0-0-link",
        "inbox-exp-1-cell-0-1-link",
        "inbox-exp-2-check-0-link",
        "inbox-exp-3-caution-link",
        "inbox-exp-4-source-link",
    ] {
        assert!(app.shows(selector), "{selector} has a link");
    }
}

/// agency#2307's fixture: an `https` address is a link that opens it, `javascript:` and `file:` are none, and a
/// Markdown link's words stay as written with its address a link of its own, so the host it opens is shown.
#[gpui::test]
fn an_https_address_opens_and_another_scheme_is_no_link(cx: &mut TestAppContext) {
    let parts = json!([
        {"type": "text", "text": "https://example.com/plans"},
        {"type": "text", "text": "javascript:alert(1)"},
        {"type": "text", "text": "file:///etc/passwd"},
        {"type": "text", "text": "[the plans](https://docs.example.com/guide)"},
    ]);
    let mut app = open(cx, team(explanation(parts), true), 1560.);
    assert!(
        !app.shows("inbox-exp-1-text-link"),
        "javascript: is no link"
    );
    assert!(!app.shows("inbox-exp-2-text-link"), "file: is no link");
    assert!(
        app.shows("inbox-exp-3-text-link"),
        "the address in a Markdown link is one"
    );
    assert_eq!(app.visual.opened_url(), None);
    click_first_words(&mut app, "inbox-exp-0-text-link");
    assert_eq!(
        app.visual.opened_url().as_deref(),
        Some("https://example.com/plans")
    );
}

/// A mock is told in its words, and nothing in it opens anything, an address in its words included.
#[gpui::test]
fn nothing_in_a_mock_opens_anything(cx: &mut TestAppContext) {
    let mut app = open(cx, team(linked_everywhere(), true), 1560.);
    assert!(app.shows("inbox-exp-5-fallback"));
    click_first_words(&mut app, "inbox-exp-5-fallback");
    assert_eq!(app.visual.opened_url(), None);
}

/// A request whose only body is its page says what the page shows, under the summary and in place of the context, and
/// an address in its words opens nothing.
#[gpui::test]
fn a_request_with_a_page_says_what_the_page_shows(cx: &mut TestAppContext) {
    let with_page = json!({
        "summary": "Pick a plan",
        "background": {"about": "The plan for May", "whyNow": "", "ifNobodyDecides": ""},
        "parts": [],
        "page": {"html": "<!doctype html><p>chart</p>", "fallback": "https://example.com/plan shows plan A costs less"},
    });
    let mut app = open(cx, team(with_page, true), 1560.);
    assert!(
        !app.shows("inbox-context"),
        "the explanation takes its place"
    );
    let [summary, page, background] = [
        "inbox-exp-summary",
        "inbox-exp-page",
        "inbox-exp-background",
    ]
    .map(|selector| app.bounds(selector).expect(selector).origin.y);
    assert!(summary < page && page < background);
    click_first_words(&mut app, "inbox-exp-page-fallback");
    assert_eq!(app.visual.opened_url(), None);
}

#[gpui::test]
fn a_request_without_a_page_says_nothing_of_one(cx: &mut TestAppContext) {
    let mut app = open(cx, team(explanation(every_part()), true), 1560.);
    assert!(!app.shows("inbox-exp-page"));
}

/// The body of the function `name` in the source `text`: from its `fn` to the next one.
fn body_of<'a>(text: &'a str, name: &str) -> &'a str {
    let start = text
        .find(&format!("fn {name}("))
        .unwrap_or_else(|| panic!("fn {name}"));
    let rest = &text[start + 3..];
    &rest[..rest.find("\n    fn ").unwrap_or(rest.len())]
}

/// The links of an author's text come only from `linked_text`, which takes the rule from `desktop_inbox::links`; the
/// labels of a change and of bars, a page and a mock are drawn without it. Only it and the sign-in's bridge open an address.
#[test]
fn links_are_made_only_by_linked_text_and_never_in_a_mock_or_a_label() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut makers = Vec::new();
    let mut sources = vec![folder];
    while let Some(path) = sources.pop() {
        if path.is_dir() {
            sources.extend(
                std::fs::read_dir(&path)
                    .unwrap()
                    .map(|entry| entry.unwrap().path()),
            );
        } else if path.extension().is_some_and(|extension| extension == "rs")
            && !path.to_string_lossy().ends_with("_tests.rs")
        {
            let text = std::fs::read_to_string(&path).unwrap();
            if text.contains("open_url") || text.contains("InteractiveText") {
                makers.push(path.file_name().unwrap().to_string_lossy().into_owned());
            }
        }
    }
    // The sign-in's bridge opens the one address the sign-in flow gives it, the node's own handoff page, in the
    // system browser; it makes no link of an author's text.
    makers.sort();
    assert_eq!(makers, ["bridge.rs", "linked_text.rs"]);
    let explanation = include_str!("explanation.rs");
    for name in ["page", "mock", "delta_row", "bar"] {
        assert!(
            !body_of(explanation, name).contains("linked_text"),
            "{name} draws no link"
        );
    }
}
