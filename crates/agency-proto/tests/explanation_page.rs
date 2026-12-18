//! An explanation's page (agency#4109): a request's main body as a whole HTML page with its scripts, and a fallback in
//! words. The node checks its shape and its limits only: a page beyond a bound is refused where a request is filed,
//! naming the bound, and left out of a view that holds one, which keeps the request and the rest of its explanation
//! ("Request pages" in docs/protocol.md).
use agency_proto::agent_tools::Ask;
use agency_proto::explanation::{limits as explanation_limits, Explanation};
use agency_proto::page::{limits, Page};
use agency_proto::view::{Request, TeamView};
use serde_json::{json, Value};

const SAMPLE: &str = include_str!("../../../testdata/request-page.sample.json");
const VIEW: &str = include_str!("../../../testdata/teamview.sample.json");
const LIMIT_VECTORS: &str = include_str!("../../../testdata/request-page-limits.json");

fn sample() -> Value {
    serde_json::from_str(SAMPLE).unwrap()
}

fn sample_request() -> Request {
    serde_json::from_value(sample()).unwrap()
}

fn page_of(html: String, fallback: &str) -> Page {
    Page {
        html,
        fallback: fallback.into(),
    }
}

/// The sample view with `requests` as its requests.
fn view_with(requests: Vec<Request>) -> TeamView {
    let mut view: TeamView = serde_json::from_str(VIEW).unwrap();
    view.requests = requests;
    view
}

/// The sample request with `id` and `page`, and its `context` empty, as an agent that leaves it to the node writes it.
fn request_with(id: &str, page: Page) -> Request {
    let mut request = sample_request();
    request.id = id.into();
    request.answer_with.target = id.into();
    request.context = String::new();
    request.explanation.as_mut().unwrap().page = Some(page);
    request
}

#[test]
fn the_sample_is_read_strictly_and_its_page_is_within_the_limits() {
    let request = sample_request();
    let explanation = request.explanation.clone().unwrap();
    let page = explanation.page.clone().expect("the sample has a page");
    assert_eq!(page.check_limits(), Ok(()));
    assert_eq!(explanation.check_limits(), Ok(()));
    assert_eq!(
        Explanation::from_value_strictly(&sample()["explanation"]),
        Ok(explanation)
    );
    assert!(page
        .html
        .contains("<script src=\"https://cdn.jsdelivr.net/npm/"));
}

#[test]
fn a_view_fills_an_empty_context_with_the_summary_and_then_the_pages_fallback() {
    let (view, left_out) = view_with(vec![sample_request()]).settled();
    assert_eq!(left_out, vec![]);
    let request = &view.requests[0];
    let explanation = request.explanation.as_ref().unwrap();
    let fallback = &explanation.page.as_ref().unwrap().fallback;
    assert_eq!(
        request.context,
        format!("{}\n{fallback}", explanation.summary)
    );
}

#[test]
fn a_page_beyond_its_bound_is_left_out_of_a_view_naming_the_bound_and_the_rest_stays() {
    let over = page_of("a".repeat(limits::HTML + 1), "A chart.");
    let (view, left_out) = view_with(vec![request_with("r-over", over)]).settled();
    let request = &view.requests[0];
    let explanation = request.explanation.as_ref().expect("the explanation stays");
    assert_eq!(explanation.page, None, "the page is left out");
    assert_eq!(left_out.len(), 1);
    assert_eq!(left_out[0].request, "r-over");
    assert_eq!(
        left_out[0].why,
        "only its page: a request's page is longer than 200000 characters"
    );
    assert_eq!(
        request.context, explanation.summary,
        "a page that was left out says nothing in context"
    );
    view.check_limits().expect("the view is within the limits");
}

#[test]
fn a_fallback_beyond_its_bound_is_left_out_of_a_view_naming_the_bound() {
    let over = page_of("<p>x</p>".into(), &"b".repeat(limits::FALLBACK + 1));
    let (view, left_out) = view_with(vec![request_with("r-over", over)]).settled();
    assert_eq!(view.requests[0].explanation.as_ref().unwrap().page, None);
    assert_eq!(
        left_out[0].why,
        "only its page: a page's fallback is longer than 2000 characters"
    );
}

#[test]
fn a_page_at_its_bounds_is_kept() {
    let at = page_of("a".repeat(limits::HTML), &"b".repeat(limits::FALLBACK));
    let (view, left_out) = view_with(vec![request_with("r-at", at.clone())]).settled();
    assert_eq!(left_out, vec![]);
    assert_eq!(
        view.requests[0].explanation.as_ref().unwrap().page,
        Some(at)
    );
}

#[test]
fn the_pages_of_a_view_are_kept_in_order_while_they_fit_and_the_rest_keep_their_explanations() {
    // Each page takes a little over 190,000 bytes, so five fit in 1 MiB and the sixth does not.
    let page = || page_of("é".repeat(95_000), "A chart.");
    let requests = (0..7)
        .map(|at| request_with(&format!("r-{at}"), page()))
        .collect();
    let (view, left_out) = view_with(requests).settled();
    let kept: Vec<bool> = view
        .requests
        .iter()
        .map(|request| request.explanation.as_ref().unwrap().page.is_some())
        .collect();
    assert_eq!(kept, [true, true, true, true, true, false, false]);
    let named: Vec<&str> = left_out.iter().map(|one| one.request.as_str()).collect();
    assert_eq!(named, ["r-5", "r-6"]);
    assert_eq!(
        left_out[0].why,
        format!(
            "only its page, since the pages of the view would pass {} bytes",
            limits::PAGES_IN_VIEW_BYTES
        )
    );
    let fallback_kept = view.requests[6].context.ends_with("A chart.");
    assert!(fallback_kept, "the fallback stays in context");
}

#[test]
fn the_pages_html_is_not_counted_in_the_whole_explanation() {
    let mut explanation = sample_request().explanation.unwrap();
    explanation.page = Some(page_of("a".repeat(limits::HTML), "A chart."));
    const { assert!(limits::HTML > explanation_limits::WHOLE) };
    assert_eq!(explanation.check_limits(), Ok(()));
}

#[test]
fn a_page_that_does_not_parse_is_left_out_by_a_lenient_read_and_refused_by_a_strict_one() {
    let mut value = sample();
    value["explanation"]["page"] = json!({ "html": 7, "fallback": "A chart." });
    let request: Request = serde_json::from_value(value.clone()).unwrap();
    let explanation = request
        .explanation
        .expect("the rest of the explanation stays");
    assert_eq!(explanation.page, None);
    let refused = Explanation::from_value_strictly(&value["explanation"]).unwrap_err();
    assert_eq!(
        refused,
        "explanation.page is not understood: no such member, or a word this release does not read"
    );
}

#[test]
fn a_member_no_page_has_is_refused_where_a_request_is_filed() {
    let mut value = sample()["explanation"].clone();
    value["page"]["libraries"] = json!(["https://unpkg.com/react@18.3.1/umd/react.js"]);
    let refused = Explanation::from_value_strictly(&value).unwrap_err();
    assert!(refused.starts_with("explanation.page"), "{refused}");
}

fn ask_with_page(page: Value) -> Ask {
    let mut explanation = sample()["explanation"].clone();
    explanation["page"] = page;
    serde_json::from_value(json!({
        "kind": "proposal",
        "title": "Keep the passkey-first sign-in screen",
        "options": [{ "key": "keep", "text": "Keep layout B" }, { "key": "back", "text": "Go back" }],
        "explanation": explanation,
    }))
    .unwrap()
}

#[test]
fn a_request_filed_with_a_page_beyond_a_bound_is_refused_naming_the_bound() {
    let over =
        ask_with_page(json!({ "html": "a".repeat(limits::HTML + 1), "fallback": "A chart." }));
    assert_eq!(
        over.check(),
        Err("a request's page is longer than 200000 characters".into())
    );
    let fallback =
        ask_with_page(json!({ "html": "<p>x</p>", "fallback": "b".repeat(limits::FALLBACK + 1) }));
    assert_eq!(
        fallback.check(),
        Err("a page's fallback is longer than 2000 characters".into())
    );
    let empty = ask_with_page(json!({ "html": " ", "fallback": "A chart." }));
    assert_eq!(empty.check(), Err("a request's page is empty".into()));
}

#[test]
fn a_request_filed_with_a_page_has_its_context_written_from_the_summary_and_the_fallback() {
    let settled = ask_with_page(json!({ "html": "<p>x</p>", "fallback": "A chart." }))
        .settled()
        .unwrap();
    let summary = sample()["explanation"]["summary"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(settled.context, format!("{summary}\nA chart."));
}

/// A text of `request-page-limits.json`: a string, or `{repeat, times}` for that string written `times` times.
fn vector_text(value: &Value) -> String {
    match value.as_str() {
        Some(text) => text.to_string(),
        None => value["repeat"]
            .as_str()
            .unwrap()
            .repeat(value["times"].as_u64().unwrap() as usize),
    }
}

/// The vectors the clients read: their limits are the node's, and each case says whether the node takes the page. A client
/// holds a page exactly when this says so (the Apple app's `ExplanationPageWireTests` reads the same file).
#[test]
fn the_shared_vectors_state_the_nodes_limits_and_say_which_pages_it_takes() {
    let vectors: Value = serde_json::from_str(LIMIT_VECTORS).unwrap();
    assert_eq!(
        vectors["limits"]["html"].as_u64(),
        Some(limits::HTML as u64)
    );
    assert_eq!(
        vectors["limits"]["fallback"].as_u64(),
        Some(limits::FALLBACK as u64)
    );
    let cases = vectors["cases"].as_array().unwrap();
    assert!(cases.iter().any(|case| case["page"] == json!(true)));
    assert!(cases.iter().any(|case| case["page"] == json!(false)));
    for case in cases {
        let page = page_of(vector_text(&case["html"]), &vector_text(&case["fallback"]));
        assert_eq!(
            page.check_limits().is_ok(),
            case["page"].as_bool().unwrap(),
            "{}",
            case["name"]
        );
    }
}
