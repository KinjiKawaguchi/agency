//! A `mock` part of an explanation (agency#1644): a static page with a title and a fallback in words. The node checks
//! its shape and its limits only; a client draws the page in its sandbox ("Mocks" in docs/protocol.md).
use agency_proto::explanation::{limits, Explanation, Part};
use agency_proto::view::Request;
use serde_json::{json, Value};

const SAMPLE: &str = include_str!("../../../testdata/request-mock.sample.json");

fn sample_value() -> Value {
    serde_json::from_str::<Value>(SAMPLE).unwrap()["explanation"].clone()
}

fn with_mock(title: &str, html: &str, fallback: &str) -> Explanation {
    let mut value = sample_value();
    value["parts"] =
        json!([{ "type": "mock", "title": title, "html": html, "fallback": fallback }]);
    serde_json::from_value(value).unwrap()
}

fn checked(title: &str, html: &str, fallback: &str) -> Result<(), String> {
    with_mock(title, html, fallback).check_limits()
}

#[test]
fn the_sample_is_read_strictly_and_its_mocks_are_pages_with_a_title_and_a_fallback() {
    let request: Request = serde_json::from_str(SAMPLE).unwrap();
    let explanation = request.explanation.unwrap();
    assert_eq!(explanation.check_limits(), Ok(()));
    assert_eq!(
        Explanation::from_value_strictly(&sample_value()),
        Ok(explanation.clone())
    );
    let mocks: Vec<_> = explanation
        .parts
        .iter()
        .filter_map(|part| match part {
            Part::Mock {
                title,
                html,
                fallback,
            } => Some((title, html, fallback)),
            _ => None,
        })
        .collect();
    assert_eq!(mocks.len(), 2);
    for (title, html, fallback) in mocks {
        assert!(!title.is_empty() && !fallback.is_empty());
        assert!(html.starts_with("<!doctype html>") && html.contains('\n'));
        assert!(html.contains("src=\"data:image/png;base64,"));
    }
}

#[test]
fn a_mocks_page_title_and_fallback_each_refuse_one_character_more() {
    let page = "x".repeat(limits::MOCK_HTML);
    assert_eq!(checked("Layout", &page, "A card."), Ok(()));
    let over = checked("Layout", &format!("{page}x"), "A card.").unwrap_err();
    assert!(over.contains("a mock part's html"), "{over}");

    let fallback = "y".repeat(limits::MOCK_FALLBACK);
    assert_eq!(checked("Layout", "<p>", &fallback), Ok(()));
    let over = checked("Layout", "<p>", &format!("{fallback}y")).unwrap_err();
    assert!(over.contains("a mock part's fallback"), "{over}");

    let title = "t".repeat(limits::TITLE);
    assert_eq!(checked(&title, "<p>", "A card."), Ok(()));
    let over = checked(&format!("{title}t"), "<p>", "A card.").unwrap_err();
    assert!(over.contains("a mock part's title"), "{over}");
}

#[test]
fn a_mock_has_a_title_a_page_and_a_fallback_and_none_is_empty() {
    for (title, html, fallback) in [
        ("", "<p>", "A card."),
        (" ", "<p>", "A card."),
        ("Layout", "", "A card."),
        ("Layout", "\n\t", "A card."),
        ("Layout", "<p>", ""),
        ("Layout", "<p>", "\n"),
    ] {
        let refused = checked(title, html, fallback).unwrap_err();
        assert!(
            refused.contains("empty"),
            "{title:?} {html:?} {fallback:?}: {refused}"
        );
    }
    for missing in ["title", "html", "fallback"] {
        let mut value = sample_value();
        value["parts"][0].as_object_mut().unwrap().remove(missing);
        assert!(
            serde_json::from_value::<Explanation>(value).is_err(),
            "a mock without {missing}"
        );
    }
}

#[test]
fn a_mocks_page_holds_newlines_and_tabs_and_no_other_hidden_character() {
    assert_eq!(checked("Layout", "<p>\n\tA</p>", "A card.\nBlue."), Ok(()));
    for page in ["<p>\r\n", "<p>\u{200B}", "<p>\u{202E}", "<p>\u{0}"] {
        let refused = checked("Layout", page, "A card.").unwrap_err();
        assert!(refused.contains("hidden"), "{page:?}: {refused}");
    }
    let refused = checked("Layout", "<p>", "A card.\tBlue.").unwrap_err();
    assert!(
        refused.contains("fallback"),
        "a tab in the fallback: {refused}"
    );
    let refused = checked("Lay\nout", "<p>", "A card.").unwrap_err();
    assert!(
        refused.contains("title"),
        "a newline in the title: {refused}"
    );
}

#[test]
fn a_full_page_fits_in_the_whole_explanation_and_the_whole_still_counts_it() {
    let page = "x".repeat(limits::MOCK_HTML);
    assert_eq!(checked("Layout", &page, "A card."), Ok(()));
    // Two full pages are within each part's limit and beyond the whole one, counted in canonical JSON.
    let mut value = sample_value();
    let mock = json!({ "type": "mock", "title": "Layout", "html": page, "fallback": "A card." });
    value["parts"] = json!([mock, mock]);
    let explanation: Explanation = serde_json::from_value(value).unwrap();
    let refused = explanation.check_limits().unwrap_err();
    assert!(
        refused.contains("an explanation is longer than"),
        "{refused}"
    );
}

#[test]
fn the_fallback_of_a_mock_is_in_the_plain_text_after_the_cautions_and_before_the_terms() {
    let mut value = sample_value();
    value["background"]["terms"] =
        json!([{ "term": "passkey", "meaning": "A sign-in without a password." }]);
    let explanation: Explanation = serde_json::from_value(value).unwrap();
    let text = explanation.plain_text(4_000);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines,
        [
            "Decide which layout the sign-in screen of the web client uses.",
            "The screen is being rebuilt for passkeys.",
            "The rebuild starts this week, and the layout decides the order of the work.",
            "Layout A is kept, since it is the one there is.",
            "The mocks show the layout only: the colors are not the app's.",
            "A card with the email field, the password field, then a blue Sign in button.",
            "A card with a blue Continue with a passkey button, the word or, then the email field.",
            "passkey: A sign-in without a password.",
        ]
    );
    assert!(!text.contains("<"), "the page is never in the plain text");
}
