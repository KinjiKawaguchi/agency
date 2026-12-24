use super::*;
use crate::mcp::page_template::{page, TemplateOption};
use crate::mcp::request_page::tokens;
use proptest::prelude::*;

fn option(key: &str, text: &str) -> AskOption {
    AskOption {
        key: key.into(),
        text: text.into(),
        is_recommended: false,
        detail: None,
    }
}

fn page_of(html: &str) -> Page {
    Page {
        html: html.into(),
        fallback: "The decision, the option proposed and its figures.".into(),
    }
}

/// A page that keeps every rule, with `body` in its body, for a request whose options are `keep` and `change`.
fn with_body(body: &str) -> String {
    format!(
        "<!DOCTYPE html><html><style>\n{}\nbody {{ color: var(--ink); }}\n</style><body>\n<section id=\"option-keep\"><h2>keep</h2></section>\n<section id=\"option-change\"><h2>change</h2></section>\n{body}\n</body></html>",
        tokens()
    )
}

fn two_options() -> Vec<AskOption> {
    vec![
        option("keep", "Keep what we have"),
        option("change", "Change it"),
    ]
}

fn problems_of(body: &str) -> Vec<Problem> {
    problems(&page_of(&with_body(body)), &two_options())
}

#[test]
fn a_page_that_keeps_every_rule_has_no_problem() {
    assert_eq!(problems_of("<p>Nothing wrong.</p>"), vec![]);
}

#[test]
fn both_examples_keep_every_rule_and_start_with_the_guides_tokens() {
    let examples = [
        (
            include_str!("../../../../../docs/request-page-examples/compare-options.html"),
            vec![
                option("keep", "Stay"),
                option("dedicated", "Move all"),
                option("split", "Split"),
            ],
        ),
        (
            include_str!("../../../../../docs/request-page-examples/screen-mock.html"),
            vec![
                option("one-step", "One step"),
                option("two-steps", "Two steps"),
            ],
        ),
    ];
    for (html, options) in examples {
        assert_eq!(
            problems(&page_of(html), &options),
            vec![],
            "an example breaks a rule"
        );
        assert!(
            html.contains(tokens()),
            "an example's tokens are not the guide's"
        );
    }
}

#[test]
fn the_template_keeps_every_rule() {
    let options = [
        TemplateOption {
            key: "keep".into(),
            text: "Keep".into(),
        },
        TemplateOption {
            key: "move".into(),
            text: "Move".into(),
        },
    ];
    let html = page("Where it runs", &options, &options[1]);
    let asked = vec![option("keep", "Keep"), option("move", "Move")];
    assert_eq!(problems(&page_of(&html), &asked), vec![]);
    assert!(
        html.contains("option: \"move\""),
        "the recommend message names the proposed option"
    );
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    /// Whatever title and options an agent gives `page_template`, the page it gets keeps every rule that `ask_owner`
    /// checks, so that an agent that only fills the template in is never refused for what the template wrote.
    #[test]
    fn the_template_keeps_every_rule_for_any_title_and_options(
        title in "\\PC{0,80}",
        options in proptest::collection::vec(("[a-z][a-z0-9_-]{0,19}", "\\PC{1,60}"), 1..8),
    ) {
        let mut seen = std::collections::BTreeSet::new();
        let options: Vec<TemplateOption> = options
            .into_iter()
            .filter(|(key, _)| seen.insert(place_of(key)))
            .map(|(key, text)| TemplateOption { key, text })
            .collect();
        let asked: Vec<AskOption> = options.iter().map(|each| option(&each.key, &each.text)).collect();
        let html = page(&title, &options, &options[0]);
        prop_assert_eq!(problems(&page_of(&html), &asked), vec![]);
    }
}

#[test]
fn an_element_the_app_takes_out_is_named_with_its_line_and_place() {
    let body =
        "<section id=\"cost\"><h2>Cost</h2>\n<a href=\"https://example.com\">more</a></section>";
    let found = problems_of(body);
    assert!(
        found
            .iter()
            .any(|problem| problem.what.starts_with("<a> is taken out")
                && problem.place.as_deref() == Some("cost")),
        "{found:?}"
    );
    let line = found
        .iter()
        .find(|problem| problem.what.starts_with("<a>"))
        .and_then(|problem| problem.line)
        .unwrap();
    let html = with_body(body);
    assert_eq!(
        html[..html.find("<a href").unwrap()].matches('\n').count() + 1,
        line
    );
    for element in [
        "<form></form>",
        "<iframe></iframe>",
        "<video></video>",
        "<meta http-equiv=\"refresh\" content=\"0\">",
        "<svg><animate/></svg>",
    ] {
        assert!(!problems_of(element).is_empty(), "{element} is not named");
    }
}

#[test]
fn an_address_is_named_unless_it_is_inline_or_a_library_of_the_list() {
    assert!(!problems_of("<img src=\"https://example.com/a.png\">").is_empty());
    assert!(
        !problems_of("<style>.a { background: url(https://example.com/a.png); }</style>")
            .is_empty()
    );
    assert!(!problems_of("<script src=\"https://example.com/chart.js\"></script>").is_empty());
    assert_eq!(
        problems_of("<img src=\"data:image/png;base64,AAAA\" alt=\"\">"),
        vec![]
    );
    assert_eq!(problems_of("<script src=\"https://cdn.jsdelivr.net/npm/chart.js@4.4.1/dist/chart.umd.js\"></script>"), vec![]);
    assert_eq!(problems_of("<svg><use href=\"#mark\"/></svg>"), vec![]);
}

#[test]
fn more_than_eight_libraries_are_named() {
    let library =
        "<script src=\"https://cdn.jsdelivr.net/npm/chart.js@4.4.1/dist/chart.umd.js\"></script>";
    assert_eq!(problems_of(&library.repeat(8)), vec![]);
    assert!(problems_of(&library.repeat(9))[0]
        .what
        .contains("more than 8"));
}

#[test]
fn a_colour_outside_the_tokens_is_named_wherever_it_is_written() {
    for written in [
        "<style>.a { color: #ff0000; }</style>",
        "<style>.a { background: rgb(1 2 3); }</style>",
        "<style>.a { border: 1px solid black; }</style>",
        "<style>@media (min-width: 400px) { .a { color: hsl(0 0% 0%); } }</style>",
        "<p style=\"color: #333\">x</p>",
        "<svg><rect fill=\"red\"/></svg>",
        "<script>bar.style.fill = '#2a78d6';</script>",
    ] {
        let found = problems_of(written);
        assert!(
            found
                .iter()
                .any(|problem| problem.what.contains("not one of the app's tokens")),
            "{written}: {found:?}"
        );
    }
}

#[test]
fn a_token_block_cut_down_to_what_the_page_uses_names_only_the_token_it_changes() {
    let cut = |ink: &str| {
        let html = with_body("").replace(
            tokens(),
            &format!(":root {{\n  --panel: light-dark(#ffffff, #15171b);\n  --ink: {ink};\n  --ok: light-dark(#148a4f, #3ccf82)\n}}"),
        );
        assert!(!html.contains("--bg"));
        problems(&page_of(&html), &two_options())
    };
    assert_eq!(cut("light-dark(#121418, #eef0f3)"), vec![]);
    let changed = cut("light-dark(#121418, #ff0000)");
    assert!(
        changed.len() == 2 && changed.iter().all(|problem| problem.line == Some(4)),
        "both colours of the changed line, and no other: {changed:?}"
    );
}

#[test]
fn a_token_a_selector_or_a_word_that_is_no_colour_is_never_taken_for_one() {
    for written in [
        "<style>#abc { color: var(--ink); grid-area: navy; }</style>",
        "<style>.a { font-family: 'Black Sans', var(--font); }</style>",
        "<svg><rect fill=\"var(--series-1)\" stroke=\"none\"/><path fill=\"url(#grad)\"/></svg>",
        "<button type=\"button\" id=\"add\">Show more</button><script>document.querySelector('#add');</script>",
    ] {
        assert_eq!(problems_of(written), vec![], "{written}");
    }
}

#[test]
fn a_control_that_looks_as_if_it_decided_is_named() {
    for control in [
        "<button>Approve</button>",
        "<button type=\"button\"><span>Choose</span> this</button>",
        "<button>Keep what we have</button>",
        "<button>keep</button>",
        "<div role=\"button\">Send</div>",
        "<input type=\"submit\" value=\"OK\">",
        "<input type=\"checkbox\">",
    ] {
        let found = problems_of(control);
        assert!(!found.is_empty(), "{control} is not named");
    }
    assert_eq!(
        problems_of("<button type=\"button\">Show the costs</button>"),
        vec![]
    );
}

#[test]
fn a_script_that_reaches_for_what_a_page_cannot_have_is_named() {
    for script in [
        "fetch('/x')",
        "localStorage.setItem('a', '1')",
        "window.confirm('sure?')",
        "new WebSocket('wss://x')",
    ] {
        assert!(
            !problems_of(&format!("<script>{script}</script>")).is_empty(),
            "{script} is not named"
        );
    }
    assert_eq!(
        problems_of("<script>function prefetch() {} prefetch();</script>"),
        vec![]
    );
}

#[test]
fn only_the_recommend_message_naming_an_option_is_sent() {
    assert_eq!(
        problems_of(
            "<script>parent.postMessage({ agency: 'recommend', option: 'keep' }, '*');</script>"
        ),
        vec![]
    );
    assert!(problems_of(
        "<script>parent.postMessage({ agency: 'recommend', option: 'other' }, '*');</script>"
    )[0]
    .what
    .contains("'other'"));
    assert!(
        problems_of("<script>parent.postMessage({ agency: 'decide' }, '*');</script>")[0]
            .what
            .contains("other than the recommend")
    );
}

#[test]
fn an_option_without_a_place_and_a_page_without_places_are_named() {
    let html = format!("<html><style>{}</style><body><section id=\"option-keep\"><h2>keep</h2></section></body></html>", tokens());
    let found = problems(&page_of(&html), &two_options());
    assert_eq!(found.len(), 1);
    assert!(
        found[0].what.contains("'change' has no place")
            && found[0].fix.contains("id=\"option-change\"")
    );
    let bare = problems(&page_of("<p>No place at all.</p>"), &[]);
    assert!(bare[0].what.contains("no named place"));
}

#[test]
fn a_page_beyond_a_limit_is_named_with_the_bound() {
    let found = problems(
        &Page {
            html: with_body(""),
            fallback: " ".into(),
        },
        &two_options(),
    );
    assert!(found[0].what.contains("fallback is empty"));
}

#[test]
fn each_problem_says_its_line_its_place_and_its_fix() {
    let said =
        problems_of("<section id=\"cost\">\n<a href=\"https://example.com\">x</a></section>")[0]
            .said();
    assert!(
        said.starts_with("line ") && said.contains("(in #cost)") && said.contains("Fix: "),
        "{said}"
    );
}
