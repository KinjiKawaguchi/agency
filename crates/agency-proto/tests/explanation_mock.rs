//! A `mock` part of an explanation (agency#1644): a static page with a title and a fallback in words. The node checks
//! its shape and its limits only; a client draws the page in its sandbox ("Mocks" in docs/protocol.md).
use agency_proto::explanation::{limits, Explanation, Part};
use agency_proto::view::Request;
use serde_json::{json, Value};

const SAMPLE: &str = include_str!("../../../testdata/request-mock.sample.json");
const AUDIO_SAMPLE: &str = include_str!("../../../testdata/request-mock-audio.sample.json");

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
fn the_pages_are_not_counted_in_the_whole_and_an_explanation_has_two_mocks_at_most() {
    let page = "x".repeat(limits::MOCK_HTML);
    let mock = json!({ "type": "mock", "title": "Layout", "html": page, "fallback": "A card." });
    let mut value = sample_value();
    value["parts"] = json!([mock, mock]);
    let two: Explanation = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(
        two.check_limits(),
        Ok(()),
        "two full pages, far beyond the whole"
    );

    value["parts"] = json!([mock, mock, mock]);
    let three: Explanation = serde_json::from_value(value.clone()).unwrap();
    let refused = three.check_limits().unwrap_err();
    assert!(refused.contains("more than 2 mock parts"), "{refused}");

    // The rest of the explanation is still counted, the title and the fallback of a mock included.
    let fallback = "y".repeat(limits::MOCK_FALLBACK);
    let long = json!({ "type": "mock", "title": "Layout", "html": "<p>", "fallback": fallback });
    let texts = (0..14).map(|_| json!({ "type": "text", "text": "z".repeat(limits::TEXT) }));
    value["parts"] = Value::Array([long.clone(), long].into_iter().chain(texts).collect());
    let over: Explanation = serde_json::from_value(value).unwrap();
    let refused = over.check_limits().unwrap_err();
    assert!(
        refused.contains("an explanation is longer than"),
        "{refused}"
    );
}

#[test]
fn a_view_keeps_mocks_in_the_order_of_its_requests_while_their_pages_fit_its_room() {
    let page = "x".repeat(limits::MOCK_HTML);
    let mock = json!({ "type": "mock", "title": "Layout", "html": page, "fallback": "A card." });
    let mut view: Value =
        serde_json::from_str(include_str!("../../../testdata/teamview.sample.json")).unwrap();
    let requests: Vec<Value> = (0..6)
        .map(|at| {
            let mut request: Value = serde_json::from_str(SAMPLE).unwrap();
            request["id"] = json!(format!("r-mock-{at}"));
            request["context"] = json!("");
            request["explanation"]["parts"] = json!([mock, mock]);
            request
        })
        .collect();
    view["requests"] = Value::Array(requests);
    let view: agency_proto::TeamView = serde_json::from_value(view).unwrap();
    let one = 2 * (limits::MOCK_HTML + 2);
    let fit = limits::MOCKS_IN_VIEW_BYTES / one;
    assert_eq!(fit, 4, "the room holds four requests of two full pages");

    let (view, left_out) = view.settled();
    for (at, request) in view.requests.iter().enumerate() {
        let explanation = request.explanation.as_ref().expect("the explanation stays");
        let mocks = explanation
            .parts
            .iter()
            .filter(|part| matches!(part, Part::Mock { .. }))
            .count();
        assert_eq!(mocks, if at < fit { 2 } else { 0 }, "request {at}");
        assert!(
            request.context.contains("A card."),
            "the fallback stays in context"
        );
    }
    let named: Vec<&str> = left_out.iter().map(|one| one.request.as_str()).collect();
    assert_eq!(named, ["r-mock-4", "r-mock-5"]);
    assert!(
        left_out[0].why.contains("only its mock parts"),
        "{}",
        left_out[0].why
    );
    assert_eq!(view.check_limits(), Ok(()));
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

#[test]
fn the_limits_are_the_numbers_the_protocol_and_the_clients_say() {
    // docs/protocol.md ("Rich requests"), the `ask_owner` schema and the clients name these numbers, so they are pinned as numbers and not through the constants.
    assert_eq!(checked("Layout", &"x".repeat(60_000), "A card."), Ok(()));
    assert!(checked("Layout", &"x".repeat(60_001), "A card.")
        .unwrap_err()
        .contains("a mock part's html"));
    assert_eq!(checked("Layout", "<p>x</p>", &"y".repeat(1_000)), Ok(()));
    assert!(checked("Layout", "<p>x</p>", &"y".repeat(1_001))
        .unwrap_err()
        .contains("a mock part's fallback"));
    assert_eq!(limits::WHOLE, 30_000);
    assert_eq!(limits::MOCKS, 2);
    assert_eq!(limits::MOCKS_IN_VIEW_BYTES, 512 * 1024);
}

#[test]
fn the_room_of_a_view_is_counted_in_canonical_bytes_and_a_page_that_fills_it_exactly_stays() {
    // A page of quotes is twice its length in canonical JSON, plus its two quotation marks. Two such pages of 32,767 quotes are 131,072 bytes, which is a quarter of the room.
    let page = "\"".repeat(32_767);
    let mock = json!({ "type": "mock", "title": "Layout", "html": page, "fallback": "A card." });
    let mut view: Value =
        serde_json::from_str(include_str!("../../../testdata/teamview.sample.json")).unwrap();
    view["requests"] = Value::Array(
        (0..5)
            .map(|at| {
                let mut request: Value = serde_json::from_str(SAMPLE).unwrap();
                request["id"] = json!(format!("r-quote-{at}"));
                request["context"] = json!("");
                request["explanation"]["parts"] = json!([mock, mock]);
                request
            })
            .collect(),
    );
    let view: agency_proto::TeamView = serde_json::from_value(view).unwrap();
    let (view, left_out) = view.settled();
    let kept: Vec<usize> = view
        .requests
        .iter()
        .map(|request| {
            request.explanation.as_ref().map_or(0, |explanation| {
                explanation
                    .parts
                    .iter()
                    .filter(|part| matches!(part, Part::Mock { .. }))
                    .count()
            })
        })
        .collect();
    assert_eq!(
        kept,
        [2, 2, 2, 2, 0],
        "four fill the room to the byte, the fifth does not fit"
    );
    let named: Vec<&str> = left_out.iter().map(|one| one.request.as_str()).collect();
    assert_eq!(named, ["r-quote-4"]);
}

#[test]
fn the_limits_of_sound_in_a_page_are_the_protocols() {
    assert_eq!(limits::MOCK_AUDIO_SOURCE, 40_000);
    assert_eq!(limits::MOCK_AUDIO_TYPES, ["audio/mp4", "audio/ogg"]);
}

/// The `src` attributes of a page, in order. A plain scan is enough for the sample, whose markup is written by hand.
fn sources(html: &str) -> Vec<&str> {
    html.split(" src=\"")
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap())
        .collect()
}

#[test]
fn the_audio_sample_is_read_strictly_and_its_sounds_keep_the_limits_a_client_takes_out_by() {
    let request: Request = serde_json::from_str(AUDIO_SAMPLE).unwrap();
    let explanation = request.explanation.unwrap();
    assert_eq!(explanation.check_limits(), Ok(()));
    let value = serde_json::from_str::<Value>(AUDIO_SAMPLE).unwrap()["explanation"].clone();
    assert_eq!(
        Explanation::from_value_strictly(&value),
        Ok(explanation.clone())
    );
    let pages: Vec<&str> = explanation
        .parts
        .iter()
        .filter_map(|part| match part {
            Part::Mock { html, .. } => Some(html.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(pages.len(), 2, "several tones in one request");
    let mut types = Vec::new();
    for page in pages {
        assert!(page.chars().count() <= limits::MOCK_HTML);
        assert!(!page.to_lowercase().contains("autoplay"));
        let players = page.matches("<audio").count();
        assert!(players >= 1, "a page with a sound has a player");
        assert_eq!(
            page.matches("<audio controls").count(),
            players,
            "controls are required"
        );
        for source in sources(page) {
            let (head, _) = source.split_once(',').expect("a data: URI has a comma");
            let kind = head.strip_prefix("data:").expect("only data: sources");
            let kind = kind.split(';').next().unwrap();
            assert!(limits::MOCK_AUDIO_TYPES.contains(&kind), "{kind}");
            assert!(source.chars().count() <= limits::MOCK_AUDIO_SOURCE);
            types.push(kind.to_string());
        }
    }
    assert_eq!(types, ["audio/mp4", "audio/ogg"]);
}
