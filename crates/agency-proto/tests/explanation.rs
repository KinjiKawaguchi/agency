//! The typed explanation of a request (agency#1181): its shape, its limits, and what a reader does with a part it
//! does not know. The shared samples carry every part: `testdata/request-explanation.sample.json` all but `mock`, and
//! `testdata/request-mock.sample.json` two mocks.
use agency_proto::about::Capability;
use agency_proto::explanation::{limits, Explanation, Part};
use agency_proto::view::{Request, TeamView};
use serde_json::{json, Value};

const SAMPLE: &str = include_str!("../../../testdata/request-explanation.sample.json");
const VIEW: &str = include_str!("../../../testdata/teamview.sample.json");
/// A request with two `mock` parts, apart from the shared sample so that a client learns the type when it draws it.
const MOCK_SAMPLE: &str = include_str!("../../../testdata/request-mock.sample.json");

fn sample_request() -> Request {
    serde_json::from_str(SAMPLE).unwrap()
}

/// The shared team view, with the sample request (the one with an explanation) among its requests.
fn sample_view() -> TeamView {
    let mut view: TeamView = serde_json::from_str(VIEW).unwrap();
    view.requests.push(sample_request());
    view
}

fn sample_explanation() -> Explanation {
    sample_request()
        .explanation
        .expect("the sample request has an explanation")
}

fn explanation_of(value: Value) -> Result<Explanation, serde_json::Error> {
    serde_json::from_value(value)
}

fn with_part(part: Value) -> Explanation {
    let mut value = serde_json::to_value(sample_explanation()).unwrap();
    value["parts"] = json!([part]);
    explanation_of(value).unwrap()
}

fn refused(explanation: &Explanation) -> String {
    explanation.check_limits().unwrap_err()
}

#[test]
fn the_samples_have_every_part_and_fit_the_limits() {
    let explanation = sample_explanation();
    assert_eq!(explanation.check_limits(), Ok(()));
    let mocks: Request = serde_json::from_str(MOCK_SAMPLE).unwrap();
    let mocks = mocks
        .explanation
        .expect("the mock sample has an explanation");
    assert_eq!(mocks.check_limits(), Ok(()));
    let mut kinds: Vec<&str> = explanation
        .parts
        .iter()
        .chain(&mocks.parts)
        .map(|part| match part {
            Part::Text { .. } => "text",
            Part::Delta { .. } => "delta",
            Part::Table { .. } => "table",
            Part::Bars { .. } => "bars",
            Part::Checklist { .. } => "checklist",
            Part::Caution { .. } => "caution",
            Part::Source { .. } => "source",
            Part::Mock { .. } => "mock",
        })
        .collect();
    kinds.sort_unstable();
    kinds.dedup();
    let mut every = agency_proto::explanation::PART_TYPES.to_vec();
    every.sort_unstable();
    assert_eq!(kinds, every);
}

#[test]
fn a_view_is_checked_down_to_the_explanation_of_a_request() {
    let mut view = sample_view();
    assert_eq!(view.check_limits(), Ok(()));
    let request: &mut Request = view.requests.last_mut().unwrap();
    request.context = "x".repeat(limits::SUMMARY + 1);
    request.explanation.as_mut().unwrap().summary = request.context.clone();
    assert!(view.check_limits().unwrap_err().contains("the summary"));
}

/// A text that a test sets in a copy of the explanation, and the limit it must keep.
type TextCase<'a> = (&'a str, Box<dyn Fn(&mut Value, String)>, usize);

#[test]
fn each_text_limit_counts_characters_and_refuses_one_more() {
    let at = |n: usize| "あ".repeat(n);
    let over = |n: usize| "x".repeat(n + 1);
    let cases: Vec<TextCase> = vec![
        (
            "the summary",
            Box::new(|v, t| v["summary"] = json!(t)),
            limits::SUMMARY,
        ),
        (
            "about",
            Box::new(|v, t| v["background"]["about"] = json!(t)),
            limits::BACKGROUND,
        ),
        (
            "whyNow",
            Box::new(|v, t| v["background"]["whyNow"] = json!(t)),
            limits::BACKGROUND,
        ),
        (
            "ifNobodyDecides",
            Box::new(|v, t| v["background"]["ifNobodyDecides"] = json!(t)),
            limits::BACKGROUND,
        ),
        (
            "a term",
            Box::new(|v, t| v["background"]["terms"][0]["term"] = json!(t)),
            limits::TERM,
        ),
        (
            "a term's meaning",
            Box::new(|v, t| v["background"]["terms"][0]["meaning"] = json!(t)),
            limits::MEANING,
        ),
        (
            "a text part",
            Box::new(|v, t| v["parts"][0]["text"] = json!(t)),
            limits::TEXT,
        ),
        (
            "a part's title",
            Box::new(|v, t| v["parts"][1]["title"] = json!(t)),
            limits::TITLE,
        ),
        (
            "a delta row's label",
            Box::new(|v, t| v["parts"][1]["rows"][0]["label"] = json!(t)),
            limits::DELTA_LABEL,
        ),
        (
            "a delta row's from",
            Box::new(|v, t| v["parts"][1]["rows"][0]["from"] = json!(t)),
            limits::DELTA_VALUE,
        ),
        (
            "a delta row's to",
            Box::new(|v, t| v["parts"][1]["rows"][0]["to"] = json!(t)),
            limits::DELTA_VALUE,
        ),
        (
            "a table's cell",
            Box::new(|v, t| v["parts"][2]["rows"][0][1] = json!(t)),
            limits::TABLE_CELL,
        ),
        (
            "a bars item's label",
            Box::new(|v, t| v["parts"][3]["items"][0]["label"] = json!(t)),
            limits::BARS_LABEL,
        ),
        (
            "a bars part's unit",
            Box::new(|v, t| v["parts"][3]["unit"] = json!(t)),
            limits::BARS_UNIT,
        ),
        (
            "a checklist item",
            Box::new(|v, t| v["parts"][4]["items"][0]["text"] = json!(t)),
            limits::CHECKLIST_TEXT,
        ),
        (
            "a caution part",
            Box::new(|v, t| v["parts"][5]["text"] = json!(t)),
            limits::CAUTION,
        ),
        (
            "a source part",
            Box::new(|v, t| v["parts"][6]["text"] = json!(t)),
            limits::SOURCE,
        ),
    ];
    for (what, set, limit) in cases {
        let build = |text: String| {
            let mut value = serde_json::to_value(sample_explanation()).unwrap();
            set(&mut value, text);
            explanation_of(value).unwrap()
        };
        assert_eq!(
            build(at(limit)).check_limits(),
            Ok(()),
            "{what} at the limit"
        );
        let error = refused(&build(over(limit)));
        assert!(error.contains(what), "{what}: {error}");
    }
}

#[test]
fn each_count_limit_refuses_one_more() {
    let sample = serde_json::to_value(sample_explanation()).unwrap();
    let grown = |path: &[&str], with: Value, count: usize| {
        let mut value = sample.clone();
        let mut slot = &mut value;
        for key in path {
            slot = &mut slot[*key];
        }
        *slot = Value::Array(vec![with; count]);
        explanation_of(value).unwrap()
    };
    let term = json!({ "term": "t", "meaning": "m" });
    let row = json!({ "label": "l", "from": "a", "to": "b" });
    let part = json!({ "type": "caution", "text": "c" });
    let item = json!({ "label": "l", "value": 1 });
    let task = json!({ "text": "t", "done": false });
    for (explanation, limit, what) in [
        (
            grown(&["background", "terms"], term.clone(), limits::TERMS),
            limits::TERMS,
            "terms",
        ),
        (
            grown(&["parts"], part.clone(), limits::PARTS),
            limits::PARTS,
            "parts",
        ),
    ] {
        assert_eq!(explanation.check_limits(), Ok(()), "{what} at the limit");
        let one_more = match what {
            "terms" => grown(&["background", "terms"], term.clone(), limit + 1),
            _ => grown(&["parts"], part.clone(), limit + 1),
        };
        assert!(refused(&one_more).contains(what), "{what}");
    }
    let rows = |n: usize| with_part(json!({ "type": "delta", "rows": vec![row.clone(); n] }));
    assert_eq!(rows(limits::DELTA_ROWS).check_limits(), Ok(()));
    assert!(refused(&rows(limits::DELTA_ROWS + 1)).contains("delta"));
    let bars = |n: usize| with_part(json!({ "type": "bars", "items": vec![item.clone(); n] }));
    assert_eq!(bars(limits::BARS_ITEMS).check_limits(), Ok(()));
    assert!(refused(&bars(limits::BARS_ITEMS + 1)).contains("bars"));
    let checks =
        |n: usize| with_part(json!({ "type": "checklist", "items": vec![task.clone(); n] }));
    assert_eq!(checks(limits::CHECKLIST_ITEMS).check_limits(), Ok(()));
    assert!(refused(&checks(limits::CHECKLIST_ITEMS + 1)).contains("checklist"));
}

#[test]
fn a_table_has_columns_and_rows_as_wide_as_they() {
    let table = |columns: Value, rows: Value, recommended: Option<u32>| {
        let mut part = json!({ "type": "table", "columns": columns, "rows": rows });
        if let Some(index) = recommended {
            part["recommended"] = json!(index);
        }
        with_part(part)
    };
    assert_eq!(
        table(json!(["", "A", "B"]), json!([["x", "1", "2"]]), Some(2)).check_limits(),
        Ok(())
    );
    let short_row = table(json!(["", "A", "B"]), json!([["x", "1"]]), None);
    assert!(refused(&short_row).contains("as many cells"));
    let long_row = table(json!(["", "A"]), json!([["x", "1", "2"]]), None);
    assert!(refused(&long_row).contains("as many cells"));
    let beyond = table(json!(["", "A"]), json!([["x", "1"]]), Some(2));
    assert!(refused(&beyond).contains("recommended"));
    let labels = table(json!(["", "A"]), json!([["x", "1"]]), Some(0));
    assert!(
        refused(&labels).contains("recommended"),
        "the first column holds the row labels"
    );
    let none = table(json!([]), json!([]), None);
    assert!(refused(&none).contains("no column"));
    let columns = vec!["c"; limits::TABLE_COLUMNS + 1];
    assert!(refused(&table(json!(columns), json!([]), None)).contains("columns"));
    let rows = vec![vec!["c"]; limits::TABLE_ROWS + 1];
    assert!(refused(&table(json!(["c"]), json!(rows), None)).contains("rows"));
}

#[test]
fn bars_hold_integers_with_a_few_decimals_and_a_max_that_is_not_zero() {
    let bars = |decimals: Option<u8>, max: Option<u32>| {
        let mut part = json!({ "type": "bars", "items": [{ "label": "a", "value": 74 }] });
        if let Some(decimals) = decimals {
            part["decimals"] = json!(decimals);
        }
        if let Some(max) = max {
            part["max"] = json!(max);
        }
        with_part(part)
    };
    assert_eq!(
        bars(Some(limits::BARS_DECIMALS), Some(100)).check_limits(),
        Ok(())
    );
    assert!(refused(&bars(Some(limits::BARS_DECIMALS + 1), None)).contains("decimals"));
    assert!(refused(&bars(None, Some(0))).contains("max"));
    let float = json!({ "type": "bars", "items": [{ "label": "a", "value": 7.4 }] });
    let mut value = serde_json::to_value(sample_explanation()).unwrap();
    value["parts"] = json!([float]);
    assert!(explanation_of(value).is_err(), "a float is not a value");
}

#[test]
fn lines_hold_no_newline_or_hidden_character_and_paragraphs_only_newlines() {
    let mut value = serde_json::to_value(sample_explanation()).unwrap();
    value["summary"] = json!("two\nlines");
    assert!(refused(&explanation_of(value).unwrap()).contains("control or hidden"));
    let text = |text: &str| with_part(json!({ "type": "text", "text": text }));
    assert_eq!(
        text("one\ntwo").check_limits(),
        Ok(()),
        "a text part has paragraphs"
    );
    for hidden in ["a\u{7}b", "a\u{200b}b", "a\u{202e}b", "a\rb"] {
        assert!(
            refused(&text(hidden)).contains("control or hidden"),
            "{hidden:?}"
        );
    }
    let row = |label: &str| {
        with_part(json!({ "type": "delta", "rows": [{ "label": label, "from": "a", "to": "b" }] }))
    };
    assert!(refused(&row("a\nb")).contains("control or hidden"));
    let source = with_part(json!({ "type": "source", "text": "a\nb" }));
    assert!(refused(&source).contains("control or hidden"));
    let caution = with_part(json!({ "type": "caution", "text": "a\nb" }));
    assert_eq!(caution.check_limits(), Ok(()));
}

#[test]
fn the_whole_explanation_is_within_its_own_limit() {
    let text = json!({ "type": "text", "text": "あ".repeat(limits::TEXT) });
    let mut value = serde_json::to_value(sample_explanation()).unwrap();
    value["parts"] = json!(vec![text; limits::PARTS]);
    let error = refused(&explanation_of(value).unwrap());
    assert!(error.contains("an explanation is longer"), "{error}");
}

#[test]
fn a_part_of_a_type_this_release_does_not_know_is_left_out_and_the_rest_stays() {
    let mut value = serde_json::to_value(sample_explanation()).unwrap();
    let known = value["parts"].as_array().unwrap().len();
    value["parts"].as_array_mut().unwrap().insert(
        1,
        json!({ "type": "chart", "series": [1, 2, 3], "title": "from a newer release" }),
    );
    let explanation = explanation_of(value).unwrap();
    assert_eq!(explanation.parts.len(), known);
    assert_eq!(explanation, sample_explanation());
    assert_eq!(explanation.check_limits(), Ok(()));
}

#[test]
fn a_part_that_does_not_parse_or_has_no_type_fails_the_read() {
    let sample = serde_json::to_value(sample_explanation()).unwrap();
    for part in [
        json!({ "type": "delta" }),
        json!({ "type": "table", "columns": ["a"] }),
        json!({ "type": "text", "text": 1 }),
        json!({ "text": "no type" }),
        json!({ "type": 3 }),
    ] {
        let mut value = sample.clone();
        value["parts"].as_array_mut().unwrap().push(part.clone());
        assert!(explanation_of(value).is_err(), "{part}");
    }
}

#[test]
fn an_explanation_that_does_not_parse_loses_the_explanation_and_not_the_view_of_its_team() {
    let sample = serde_json::to_value(sample_view()).unwrap();
    let last = sample["requests"].as_array().unwrap().len() - 1;
    for part in [
        json!({ "type": "bars", "items": [{ "label": "Now", "value": 7.4 }] }),
        json!({ "type": "checklist", "items": [{ "text": "Tested", "done": "yes" }] }),
        json!({ "type": "delta" }),
        json!({ "text": "no type" }),
    ] {
        let mut value = sample.clone();
        value["requests"][last]["explanation"]["parts"]
            .as_array_mut()
            .unwrap()
            .push(part.clone());
        let view: TeamView = serde_json::from_value(value).expect("the view still reads");
        let request = &view.requests[last];
        assert_eq!(request.explanation, None, "{part}");
        assert_eq!(request.context, sample_request().context, "{part}");
    }
    let view: TeamView = serde_json::from_value(sample).unwrap();
    assert_eq!(view.requests[last].explanation, Some(sample_explanation()));
}

#[test]
fn the_summary_the_background_and_the_parts_are_required_members() {
    let sample = serde_json::to_value(sample_explanation()).unwrap();
    for (path, key) in [
        (None, "summary"),
        (None, "background"),
        (None, "parts"),
        (Some("background"), "about"),
        (Some("background"), "whyNow"),
        (Some("background"), "ifNobodyDecides"),
    ] {
        let mut value = sample.clone();
        let holder = match path {
            Some(path) => &mut value[path],
            None => &mut value,
        };
        holder.as_object_mut().unwrap().remove(key);
        assert!(explanation_of(value).is_err(), "{key}");
    }
    let mut empty = sample.clone();
    empty["summary"] = json!("");
    empty["background"]["about"] = json!("");
    empty["parts"] = json!([]);
    assert_eq!(explanation_of(empty).unwrap().check_limits(), Ok(()));
}

#[test]
fn an_explanation_is_strings_booleans_and_integers_only() {
    fn walk(value: &Value) {
        match value {
            Value::Number(number) => assert!(number.is_u64(), "{number} is not an integer"),
            Value::Array(items) => items.iter().for_each(walk),
            Value::Object(members) => members.values().for_each(walk),
            Value::Null => panic!("an explanation holds no null"),
            _ => {}
        }
    }
    walk(&serde_json::to_value(sample_explanation()).unwrap());
}

#[test]
fn the_capability_is_named_and_the_sample_about_lists_it() {
    assert_eq!(
        Capability::parse("richRequests"),
        Some(Capability::RichRequests)
    );
    let about: Value =
        serde_json::from_str(include_str!("../../../testdata/about.sample.json")).unwrap();
    assert!(about["capabilities"]
        .as_array()
        .unwrap()
        .contains(&json!("richRequests")));
}

#[test]
fn the_context_of_a_request_with_an_explanation_begins_with_its_summary() {
    let mut request = sample_request();
    let summary = request.explanation.as_ref().unwrap().summary.clone();
    assert!(request.context.starts_with(&summary));
    let mut view = sample_view();
    assert_eq!(view.check_limits(), Ok(()));
    for context in ["", "Another text.", " ", &summary[1..]] {
        request.context = context.to_owned();
        view.requests.pop();
        view.requests.push(request.clone());
        let error = view.check_limits().unwrap_err();
        assert!(
            error.contains("does not begin with the summary"),
            "{context:?}: {error}"
        );
    }
    request.context = format!("{summary} And more.");
    view.requests.pop();
    view.requests.push(request);
    assert_eq!(
        view.check_limits(),
        Ok(()),
        "more after the summary is the author's"
    );
}

#[test]
fn an_empty_context_is_filled_from_the_summary_and_the_background() {
    let mut request = sample_request();
    request.context = String::new();
    let explanation = request.explanation.clone().unwrap();
    request.fill_context();
    let lines: Vec<&str> = request.context.lines().collect();
    assert_eq!(lines[0], explanation.summary);
    assert_eq!(lines[1], explanation.background.about);
    assert_eq!(lines[2], explanation.background.why_now);
    assert_eq!(lines[3], explanation.background.if_nobody_decides);
    assert_eq!(
        lines[4], "The usage limit is shared with the other teams of the org.",
        "the text of each caution comes after the background and before the terms"
    );
    assert_eq!(
        lines[5],
        "forecast: The date the board's numbers say the epic is done, with 80% confidence."
    );
    assert_eq!(lines.len(), 6);
    let mut view = sample_view();
    view.requests.pop();
    view.requests.push(request.clone());
    assert_eq!(view.check_limits(), Ok(()));
    let mut again = request.clone();
    again.fill_context();
    assert_eq!(
        again.context, request.context,
        "a context that is there is left"
    );
    let mut plain = sample_view().requests[0].clone();
    plain.context = String::new();
    plain.fill_context();
    assert_eq!(plain.context, "", "a request with no explanation is left");
}

#[test]
fn a_filled_context_stops_before_the_piece_that_would_pass_its_limit() {
    use agency_proto::view::limits as view_limits;
    let mut request = sample_request();
    let mut explanation = serde_json::to_value(sample_explanation()).unwrap();
    explanation["summary"] = json!("S".repeat(limits::SUMMARY));
    for key in ["about", "whyNow", "ifNobodyDecides"] {
        explanation["background"][key] = json!("あ".repeat(limits::BACKGROUND));
    }
    explanation["background"]["terms"] = json!(vec![
        json!({ "term": "t", "meaning": "m".repeat(limits::MEANING) });
        limits::TERMS
    ]);
    request.explanation = Some(explanation_of(explanation).unwrap());
    request.context = String::new();
    request.fill_context();
    let count = request.context.chars().count();
    assert!(count <= view_limits::CONTEXT, "{count}");
    assert!(request.context.starts_with(&"S".repeat(limits::SUMMARY)));
    assert_eq!(
        request.context.lines().count(),
        4 + 1 + 2,
        "the four texts, the caution and the two terms that fit; the third term would pass the limit"
    );
    let mut view = sample_view();
    view.requests.pop();
    view.requests.push(request);
    assert_eq!(view.check_limits(), Ok(()));
}

#[test]
fn a_tables_header_cells_are_checked_like_its_other_cells() {
    let table = |header: String| {
        with_part(json!({
            "type": "table",
            "columns": ["", header],
            "rows": [["x", "1"]],
        }))
    };
    assert_eq!(table("A".repeat(limits::TABLE_CELL)).check_limits(), Ok(()));
    let long = table("A".repeat(limits::TABLE_CELL + 1));
    assert!(refused(&long).contains("cell"), "{}", refused(&long));
    let hidden = table("A\nB".into());
    assert!(refused(&hidden).contains("hidden"), "{}", refused(&hidden));
}

#[test]
fn white_space_before_the_summary_does_not_matter_to_the_context_either() {
    let mut request = sample_request();
    let mut explanation = serde_json::to_value(sample_explanation()).unwrap();
    explanation["summary"] = json!("  Decide it.");
    request.explanation = Some(explanation_of(explanation).unwrap());
    let mut view = sample_view();
    view.requests.pop();
    for context in ["Decide it. More.", "\n Decide it. More.", "   Decide it."] {
        request.context = context.to_owned();
        let mut one = view.clone();
        one.requests.push(request.clone());
        assert_eq!(one.check_limits(), Ok(()), "{context:?}");
    }
}

#[test]
fn the_filled_context_has_no_empty_line_for_an_empty_text_of_the_background() {
    let mut request = sample_request();
    let mut explanation = serde_json::to_value(sample_explanation()).unwrap();
    explanation["summary"] = json!("Decide it.");
    explanation["background"]["about"] = json!("");
    explanation["background"]["whyNow"] = json!("Because.");
    explanation["background"]["ifNobodyDecides"] = json!("");
    explanation["background"]["terms"] = json!([]);
    explanation["parts"] = json!([]);
    request.explanation = Some(explanation_of(explanation).unwrap());
    request.context = String::new();
    request.fill_context();
    assert_eq!(request.context, "Decide it.\nBecause.");
}

#[test]
fn a_filled_context_takes_a_piece_that_ends_exactly_at_its_limit_and_counts_each_newline() {
    use agency_proto::view::limits as view_limits;
    let mut request = sample_request();
    let filled = |summary: usize, about: usize| {
        let mut explanation = serde_json::to_value(sample_explanation()).unwrap();
        explanation["summary"] = json!("S".repeat(summary));
        explanation["background"]["about"] = json!("a".repeat(about));
        explanation["background"]["whyNow"] = json!("");
        explanation["background"]["ifNobodyDecides"] = json!("");
        explanation["background"]["terms"] = json!([]);
        explanation["parts"] = json!([]);
        explanation_of(explanation).unwrap()
    };
    let fits = view_limits::CONTEXT - limits::SUMMARY - 1;
    request.explanation = Some(filled(limits::SUMMARY, fits));
    request.context = String::new();
    request.fill_context();
    assert_eq!(
        request.context.chars().count(),
        view_limits::CONTEXT,
        "the summary, a newline and the text end exactly at the limit"
    );
    request.explanation = Some(filled(limits::SUMMARY, fits + 1));
    request.context = String::new();
    request.fill_context();
    assert_eq!(
        request.context,
        "S".repeat(limits::SUMMARY),
        "one more character, newline included, does not fit"
    );
}

#[test]
fn an_effect_this_release_does_not_know_is_read_as_none() {
    let row = |effect: Value| {
        with_part(json!({
            "type": "delta",
            "rows": [{ "label": "l", "from": "a", "to": "b", "effect": effect }]
        }))
    };
    for (word, expected) in [
        ("better", Some(agency_proto::explanation::Effect::Better)),
        ("worse", Some(agency_proto::explanation::Effect::Worse)),
        ("neutral", None),
        ("a word of a later release", None),
    ] {
        let explanation = row(json!(word));
        let Part::Delta { rows, .. } = &explanation.parts[0] else {
            panic!("a delta part")
        };
        assert_eq!(rows[0].effect, expected, "{word}");
    }
    let mut value = serde_json::to_value(sample_explanation()).unwrap();
    value["parts"] = json!([{ "type": "delta", "rows": [{ "label": "l", "from": "a", "to": "b", "effect": 3 }] }]);
    assert!(explanation_of(value).is_err(), "a number is no word");
}

#[test]
fn a_caution_comes_before_the_terms_and_is_missed_only_when_the_background_reached_the_limit() {
    use agency_proto::view::limits as view_limits;
    let build = |about: usize| {
        let mut request = sample_request();
        let mut explanation = serde_json::to_value(sample_explanation()).unwrap();
        explanation["summary"] = json!("S");
        explanation["background"]["about"] = json!("a".repeat(about));
        explanation["background"]["whyNow"] = json!("");
        explanation["background"]["ifNobodyDecides"] = json!("");
        explanation["background"]["terms"] = json!(vec![
            json!({ "term": "t", "meaning": "m".repeat(limits::MEANING) });
            limits::TERMS
        ]);
        explanation["parts"] = json!([{ "type": "caution", "text": "Mind the limit." }]);
        request.explanation = Some(explanation_of(explanation).unwrap());
        request.context = String::new();
        request.fill_context();
        request.context
    };
    let context = build(limits::BACKGROUND);
    let lines: Vec<&str> = context.lines().collect();
    assert_eq!(
        lines[2], "Mind the limit.",
        "before the long terms: {lines:?}"
    );
    assert!(lines[3].starts_with("t: m"), "{lines:?}");
    let full = build(view_limits::CONTEXT - 3);
    assert!(
        !full.contains("Mind the limit."),
        "a background that fills the limit leaves the caution out"
    );
}

#[test]
fn what_an_agent_wrote_is_read_strictly_and_a_difference_is_named_by_its_place() {
    let written = serde_json::to_value(sample_explanation()).unwrap();
    assert_eq!(
        Explanation::from_value_strictly(&written),
        Ok(sample_explanation())
    );
    let refused = |edit: &dyn Fn(&mut Value)| {
        let mut value = written.clone();
        edit(&mut value);
        Explanation::from_value_strictly(&value).unwrap_err()
    };
    let effect = refused(&|v| v["parts"][1]["rows"][0]["effect"] = json!("wrse"));
    assert!(
        effect.contains("explanation.parts[1].rows[0].effect is not understood"),
        "{effect}"
    );
    let typo = refused(&|v| v["parts"][2]["recomended"] = json!(2));
    assert!(typo.contains("explanation.parts[2].recomended"), "{typo}");
    let top = refused(&|v| v["summery"] = json!("x"));
    assert!(top.contains("explanation.summery"), "{top}");
    let nested = refused(&|v| v["background"]["terms"][0]["meening"] = json!("x"));
    assert!(
        nested.contains("explanation.background.terms[0].meening"),
        "{nested}"
    );
    let null = refused(&|v| v["parts"][0]["title"] = Value::Null);
    assert!(null.contains("explanation.parts[0].title"), "{null}");
    let long = refused(&|v| v[&"k".repeat(200)] = json!("x"));
    assert!(long.len() < 200, "a name is cut: {long}");
    let hidden = refused(&|v| v["a\u{202e}b"] = json!("x"));
    assert!(
        !hidden.contains('\u{202e}'),
        "a name is made printable: {hidden}"
    );
}

#[test]
fn a_requests_explanation_has_no_tone_and_a_word_that_is_not_one_fails_the_read() {
    let text = with_part(json!({ "type": "text", "text": "x", "tone": "warn" }));
    assert!(refused(&text).contains("no tone"));
    let table = with_part(json!({
        "type": "table", "columns": ["", "A"], "rows": [["x", "1"]],
        "tones": [{ "row": 0, "column": 1, "tone": "good" }]
    }));
    assert!(refused(&table).contains("no tone"));
    let none = with_part(
        json!({ "type": "table", "columns": ["", "A"], "rows": [["x", "1"]], "tones": [] }),
    );
    assert_eq!(
        none.check_limits(),
        Ok(()),
        "an empty list of tones is none"
    );
    let mut value = serde_json::to_value(sample_explanation()).unwrap();
    value["parts"] = json!([{ "type": "text", "text": "x", "tone": "red" }]);
    assert!(
        explanation_of(value).is_err(),
        "a word that is not good or warn does not parse"
    );
}
