mod support;

use desktop_inbox::{
    Background, Bar, Check, DeltaRow, Detail, Effect, Explanation, MOCK_HTML_LIMIT, Part, Term,
    number_text, wide_flags,
};
use serde_json::{Value, json};
use support::*;

/// The explanation of the one request of a team read through the client, whose request carries `fields` besides.
fn read_explanation(fields: Value) -> Option<Explanation> {
    let mut team = team("acme", "app", "Title", vec![]);
    team["view"]["requests"] = json!([overlay(&team["view"]["requests"][0], fields)]);
    let inbox = loaded(vec![team]);
    let key = &inbox.visible().unwrap()[0].key;
    match inbox.data().unwrap().detail(key) {
        Some(Detail::Request(detail)) => detail.explanation.map(|explanation| *explanation),
        other => panic!("not a request: {other:?}"),
    }
}

/// The parts of an explanation that has only these.
fn parts(parts: Value) -> Vec<Part> {
    Explanation::of(&json!({"summary": "", "background": {}, "parts": parts}))
        .map(|explanation| explanation.parts)
        .unwrap_or_default()
}

fn text(text: &str) -> Part {
    Part::Text {
        title: None,
        text: text.to_owned(),
    }
}

fn bars(items: Vec<Bar>) -> Part {
    Part::Bars {
        title: None,
        unit: None,
        items,
    }
}

fn bar(label: &str, number: &str, fill: f64) -> Bar {
    Bar {
        label: label.to_owned(),
        number: number.to_owned(),
        fill,
    }
}

#[test]
fn every_kind_of_part_is_read_through_the_client_in_the_order_given() {
    let explanation = read_explanation(json!({"explanation": {
        "summary": " Pick a plan ",
        "background": {
            "about": "The\u{202E} plan\nfor May",
            "whyNow": "The trial ends",
            "ifNobodyDecides": "",
            "terms": [{"term": "Seat", "meaning": "One person"}, {"term": "Gap"}],
        },
        "parts": [
            {"type": "text", "title": "Plans", "text": "Two plans\nare left"},
            {"type": "delta", "rows": [{"label": "Cost", "from": "$4", "to": "$6", "effect": "worse"}]},
            {"type": "table", "columns": ["", "A", "B"], "rows": [["Seats", "5", "10"]], "recommended": 2},
            {"type": "bars", "unit": "%", "decimals": 1, "items": [{"label": "A", "value": 74}, {"label": "B", "value": 37}]},
            {"type": "checklist", "items": [{"text": "Budget", "done": true}, {"text": "Legal"}]},
            {"type": "mock", "title": "New page", "html": "<p>page</p>", "fallback": "A page with two buttons"},
            {"type": "caution", "text": "Prices may change"},
            {"type": "source", "text": "The vendor's list"},
            {"type": "video", "text": "not known here"},
        ],
        "page": {"html": "<!doctype html><p>chart</p>", "fallback": "A chart:\nplan A\u{202E} costs less"},
    }}));
    assert_eq!(
        explanation,
        Some(Explanation {
            summary: Some("Pick a plan".into()),
            page: Some("A chart:\nplan A? costs less".into()),
            background: Background {
                about: Some("The? plan\nfor May".into()),
                why_now: Some("The trial ends".into()),
                if_nobody_decides: None,
                terms: vec![Term {
                    term: "Seat".into(),
                    meaning: "One person".into(),
                }],
            },
            parts: vec![
                Part::Text {
                    title: Some("Plans".into()),
                    text: "Two plans\nare left".into(),
                },
                Part::Delta {
                    title: None,
                    rows: vec![DeltaRow {
                        label: "Cost".into(),
                        before: "$4".into(),
                        after: "$6".into(),
                        effect: Some(Effect::Worse),
                    }],
                },
                Part::Table {
                    title: None,
                    columns: vec!["".into(), "A".into(), "B".into()],
                    rows: vec![vec!["Seats".into(), "5".into(), "10".into()]],
                    recommended: Some(2),
                },
                Part::Bars {
                    title: None,
                    unit: Some("%".into()),
                    items: vec![bar("A", "7.4", 1.0), bar("B", "3.7", 0.5)],
                },
                Part::Checklist {
                    title: None,
                    items: vec![
                        Check {
                            text: "Budget".into(),
                            is_done: true,
                        },
                        Check {
                            text: "Legal".into(),
                            is_done: false,
                        },
                    ],
                },
                Part::Mock {
                    title: Some("New page".into()),
                    fallback: "A page with two buttons".into(),
                },
                Part::Caution {
                    text: "Prices may change".into(),
                },
                Part::Source {
                    text: "The vendor's list".into(),
                },
            ],
        })
    );
}

#[test]
fn a_request_without_an_explanation_or_with_nothing_to_draw_has_none() {
    assert_eq!(read_explanation(json!({})), None);
    assert_eq!(read_explanation(json!({"explanation": null})), None);
    assert_eq!(read_explanation(json!({"explanation": "plain"})), None);
    let empty = json!({
        "summary": " ",
        "background": {"about": "", "whyNow": " ", "ifNobodyDecides": "", "terms": [{"term": "Gap"}]},
        "parts": [{"type": "text", "text": " "}, {"type": "video"}, "not a part"],
    });
    assert_eq!(Explanation::of(&empty), None);
    let summary_only = json!({"summary": "Pick one", "background": {}, "parts": []});
    assert_eq!(
        Explanation::of(&summary_only).map(|explanation| explanation.summary),
        Some(Some("Pick one".into()))
    );
}

/// A request filed with a page may have nothing else to draw: its words are then all the person has to decide from.
#[test]
fn a_page_is_told_in_its_words_and_is_enough_to_draw() {
    let page = |page: Value| {
        Explanation::of(&json!({"summary": "", "background": {}, "parts": [], "page": page}))
            .map(|explanation| explanation.page)
    };
    assert_eq!(
        page(json!({"html": "<p>chart</p>", "fallback": " Plan A costs less "})),
        Some(Some("Plan A costs less".into()))
    );
    assert_eq!(page(json!({"html": "<p>chart</p>", "fallback": " "})), None);
    assert_eq!(page(json!({"html": "<p>chart</p>"})), None);
    assert_eq!(page(json!("Plan A costs less")), None);
    assert_eq!(page(Value::Null), None);
}

/// The page every client is tested with is told by its fallback, whole.
#[test]
fn the_shared_sample_page_is_told_by_its_fallback() {
    let request: Value = serde_json::from_str(include_str!(
        "../../../../testdata/request-page.sample.json"
    ))
    .unwrap();
    let fallback = request["explanation"]["page"]["fallback"].as_str().unwrap();
    assert_eq!(
        Explanation::of(&request["explanation"]).and_then(|explanation| explanation.page),
        Some(fallback.to_owned())
    );
}

#[test]
fn a_part_with_nothing_to_draw_is_left_out() {
    let read = parts(json!([
        {"type": "text", "text": "  "},
        {"type": "caution", "text": ""},
        {"type": "source"},
        {"type": "delta", "rows": [{"label": "Cost", "from": "$4"}]},
        {"type": "checklist", "items": [{"done": true}]},
        {"type": "bars", "items": [{"label": "A", "value": -1}, {"label": " ", "value": 3}]},
        {"type": "table", "columns": [], "rows": [[]]},
        {"type": "mock", "html": "<p>page</p>", "fallback": " "},
        {"type": "text", "text": "kept"},
    ]));
    assert_eq!(read, [text("kept")]);
}

#[test]
fn a_table_keeps_only_the_rows_as_wide_as_its_columns() {
    let read = parts(json!([
        {"type": "table", "columns": ["", "A"], "rows": [["Seats", "5"], ["Short"], ["Long", "1", "2"], "not a row"]},
        {"type": "table", "columns": ["", "A"], "rows": [["Short"]]},
    ]));
    assert_eq!(
        read,
        [Part::Table {
            title: None,
            columns: vec!["".into(), "A".into()],
            rows: vec![vec!["Seats".into(), "5".into()]],
            recommended: None,
        }]
    );
}

#[test]
fn the_recommended_column_counts_from_one_to_the_last() {
    let recommended = |marked: Value| match &parts(json!([
        {"type": "table", "columns": ["", "A", "B"], "rows": [["Seats", "5", "10"]], "recommended": marked},
    ]))[..]
    {
        [Part::Table { recommended, .. }] => *recommended,
        other => panic!("not one table: {other:?}"),
    };
    assert_eq!(recommended(json!(0)), None, "the column of the names");
    assert_eq!(recommended(json!(1)), Some(1));
    assert_eq!(recommended(json!(2)), Some(2));
    assert_eq!(recommended(json!(3)), None, "past the last column");
    assert_eq!(recommended(json!(-1)), None);
    assert_eq!(recommended(json!("1")), None);
}

#[test]
fn a_bars_number_is_written_from_the_integers_digits() {
    assert_eq!(number_text(74, 1), "7.4");
    assert_eq!(number_text(5, 2), "0.05");
    assert_eq!(number_text(1234, 0), "1234");
    assert_eq!(number_text(1000, 3), "1.000");
    // 0.1 + 0.2 in floating point is 0.30000000000000004: the digits never go through a float.
    assert_eq!(number_text(3, 1), "0.3");
    let numbers = |decimals: Value| match &parts(json!([
        {"type": "bars", "decimals": decimals, "items": [{"label": "A", "value": 12345}]},
    ]))[..]
    {
        [Part::Bars { items, .. }] => items[0].number.clone(),
        other => panic!("not one bars: {other:?}"),
    };
    assert_eq!(numbers(json!(2)), "123.45");
    assert_eq!(numbers(json!(7)), "12.345", "at most three decimals");
    assert_eq!(numbers(json!(-2)), "12345", "no fewer than none");
    assert_eq!(numbers(json!("2")), "12345");
}

#[test]
fn a_bar_is_filled_from_none_to_whole() {
    let fills = |part: Value| match &parts(json!([part]))[..] {
        [Part::Bars { items, .. }] => items.iter().map(|bar| bar.fill).collect::<Vec<_>>(),
        other => panic!("not one bars: {other:?}"),
    };
    let items = json!([{"label": "A", "value": 100}, {"label": "B", "value": 25}]);
    assert_eq!(
        fills(json!({"type": "bars", "max": 50, "items": items})),
        [1.0, 0.5],
        "a value above max fills the bar"
    );
    assert_eq!(
        fills(json!({"type": "bars", "items": items})),
        [1.0, 0.25],
        "without max the largest fills it"
    );
    assert_eq!(
        fills(json!({"type": "bars", "max": 0, "items": items})),
        [1.0, 0.25]
    );
    assert_eq!(
        fills(json!({"type": "bars", "items": [{"label": "A", "value": 0}]})),
        [0.0]
    );
    assert_eq!(
        parts(json!([{"type": "bars", "items": [{"label": "A", "value": 7}]}])),
        [bars(vec![bar("A", "7", 1.0)])]
    );
}

#[test]
fn a_mock_is_told_in_its_words_and_as_a_text_without_html_to_show() {
    let mock = |html: Value| {
        parts(json!([{"type": "mock", "title": "Page", "html": html, "fallback": "Two buttons"}]))
    };
    let told = [Part::Mock {
        title: Some("Page".into()),
        fallback: "Two buttons".into(),
    }];
    let as_text = [Part::Text {
        title: Some("Page".into()),
        text: "Two buttons".into(),
    }];
    assert_eq!(mock(json!("<p>page</p>")), told);
    assert_eq!(
        mock(json!("é".repeat(MOCK_HTML_LIMIT))),
        told,
        "at the limit"
    );
    assert_eq!(
        mock(json!("é".repeat(MOCK_HTML_LIMIT + 1))),
        as_text,
        "past it"
    );
    // The web counts in UTF-16 units: one character outside the basic plane is two.
    assert_eq!(mock(json!("😀".repeat(MOCK_HTML_LIMIT / 2 + 1))), as_text);
    assert_eq!(mock(json!(" ")), as_text);
    assert_eq!(mock(Value::Null), as_text);
}

#[test]
fn a_delta_says_better_or_worse_only_when_the_author_did() {
    let effects = parts(json!([{"type": "delta", "rows": [
        {"label": "A", "from": "1", "to": "2", "effect": "better"},
        {"label": "B", "from": "1", "to": "2", "effect": "worse"},
        {"label": "C", "from": "1", "to": "2", "effect": "great"},
        {"label": "D", "from": "1", "to": "2"},
    ]}]));
    let [Part::Delta { rows, .. }] = &effects[..] else {
        panic!("not one delta: {effects:?}");
    };
    let effects: Vec<_> = rows.iter().map(|row: &DeltaRow| row.effect).collect();
    assert_eq!(
        effects,
        [Some(Effect::Better), Some(Effect::Worse), None, None]
    );
}

#[test]
fn a_text_keeps_its_lines_and_a_line_is_one() {
    let read = parts(json!([
        {"type": "text", "title": " A\ntitle ", "text": " one\ntwo\t"},
        {"type": "checklist", "items": [{"text": "first\nsecond"}]},
    ]));
    let one_line = desktop_client::printable("first\nsecond");
    assert_ne!(
        one_line, "first\nsecond",
        "a line break is no part of a line"
    );
    assert_eq!(
        read,
        [
            Part::Text {
                title: Some(desktop_client::printable("A\ntitle")),
                text: "one\ntwo".into(),
            },
            Part::Checklist {
                title: None,
                items: vec![Check {
                    text: one_line,
                    is_done: false,
                }],
            },
        ]
    );
}

#[test]
fn a_small_part_alone_between_wide_ones_takes_the_whole_width() {
    let small = || bars(vec![bar("A", "1", 1.0)]);
    let caution = || Part::Caution { text: "c".into() };
    assert_eq!(wide_flags(&[small()]), [true]);
    assert_eq!(
        wide_flags(&[text("a"), small(), caution()]),
        [true, true, true]
    );
    assert_eq!(
        wide_flags(&[text("a"), small(), small(), text("b")]),
        [true, false, false, true]
    );
    assert_eq!(wide_flags(&[small(), small()]), [false, false]);
    assert_eq!(
        wide_flags(&[small(), small(), small()]),
        [false, false, false]
    );
    assert_eq!(wide_flags(&[small(), text("a")]), [true, true]);
    assert_eq!(wide_flags(&[]), Vec::<bool>::new());
}
