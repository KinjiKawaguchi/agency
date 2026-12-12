use super::*;
use proptest::prelude::*;

fn page() -> Page {
    Page {
        html: "<!doctype html><p id=a>Two layouts</p><script>document.getElementById('a').textContent += '.'</script>".into(),
        fallback: "Two layouts side by side.\nThe first keeps the email field first.".into(),
    }
}

fn refusal(page: &Page) -> String {
    page.check_limits().expect_err("refused")
}

#[test]
fn a_page_within_its_limits_is_taken() {
    page().check_limits().expect("within");
    let at_the_bounds = Page {
        html: "a".repeat(limits::HTML),
        fallback: "b".repeat(limits::FALLBACK),
    };
    at_the_bounds.check_limits().expect("at the bounds");
}

#[test]
fn each_limit_is_refused_one_past_its_bound_naming_the_bound() {
    let html = Page {
        html: "a".repeat(limits::HTML + 1),
        ..page()
    };
    assert_eq!(
        refusal(&html),
        "a request's page is longer than 200000 characters"
    );
    let fallback = Page {
        fallback: "b".repeat(limits::FALLBACK + 1),
        ..page()
    };
    assert_eq!(
        refusal(&fallback),
        "a page's fallback is longer than 2000 characters"
    );
}

#[test]
fn an_empty_page_or_fallback_is_refused() {
    let html = Page {
        html: " \n ".into(),
        ..page()
    };
    assert_eq!(refusal(&html), "a request's page is empty");
    let fallback = Page {
        fallback: "\n".into(),
        ..page()
    };
    assert_eq!(refusal(&fallback), "a page's fallback is empty");
}

#[test]
fn a_control_character_is_refused_in_the_page_and_the_fallback() {
    let html = Page {
        html: "<p>\u{7}</p>".into(),
        ..page()
    };
    assert!(refusal(&html).contains("control"));
    let fallback = Page {
        fallback: "a\tb".into(),
        ..page()
    };
    assert!(refusal(&fallback).contains("hidden"));
    Page {
        html: "<p>\n\t\r</p>".into(),
        ..page()
    }
    .check_limits()
    .expect("newlines and tabs");
}

#[test]
fn a_page_that_does_not_parse_is_read_as_none() {
    #[derive(Deserialize)]
    struct Holder {
        #[serde(default, deserialize_with = "page_or_none")]
        page: Option<Page>,
    }
    let read = |text: &str| serde_json::from_str::<Holder>(text).expect("read").page;
    assert_eq!(read(r#"{ "page": { "html": 1, "fallback": "x" } }"#), None);
    assert_eq!(read(r#"{ "page": "html" }"#), None);
    assert_eq!(read("{}"), None);
    assert_eq!(
        read(r#"{ "page": { "html": "<p>x</p>", "fallback": "x" } }"#),
        Some(Page {
            html: "<p>x</p>".into(),
            fallback: "x".into()
        })
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Property: a page is taken exactly when each of its texts is within its bound, counted in characters, whatever
    /// their lengths.
    #[test]
    fn a_page_is_taken_exactly_within_its_bounds(
        html in (limits::HTML - 2)..=(limits::HTML + 2),
        fallback in (limits::FALLBACK - 2)..=(limits::FALLBACK + 2),
    ) {
        let page = Page { html: "é".repeat(html), fallback: "é".repeat(fallback) };
        let is_within = html <= limits::HTML && fallback <= limits::FALLBACK;
        prop_assert_eq!(page.check_limits().is_ok(), is_within);
        if !is_within {
            let why = page.check_limits().unwrap_err();
            let bound = if html > limits::HTML { limits::HTML } else { limits::FALLBACK };
            prop_assert!(why.contains(&bound.to_string()), "{}", why);
        }
    }
}

#[test]
fn the_limits_are_the_protocols_numbers() {
    assert_eq!(limits::HTML, 200_000);
    assert_eq!(limits::FALLBACK, 2_000);
    assert_eq!(limits::LIBRARIES, 8);
    assert_eq!(limits::PAGES_IN_VIEW_BYTES, 1_048_576);
    assert_eq!(limits::LIBRARY_FILE_BYTES, 4_194_304);
    assert_eq!(limits::LIBRARIES_PER_PAGE_BYTES, 8_388_608);
    assert_eq!(limits::LIBRARY_CACHE_BYTES, 268_435_456);
    assert_eq!(limits::LIBRARY_READS_PER_MINUTE, 60);
    assert_eq!(limits::LIBRARY_CONNECT_SECONDS, 5);
    assert_eq!(limits::LIBRARY_FETCH_SECONDS, 20);
}
