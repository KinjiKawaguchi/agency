use super::looks_secret;
use serde_json::Value;

/// `testdata/secret-texts.json`: what every implementation of the rule holds, and what none does.
fn cases(kind: &str) -> Vec<(String, String)> {
    let file: Value =
        serde_json::from_str(include_str!("../../../../testdata/secret-texts.json")).unwrap();
    file[kind]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| {
            (
                case["why"].as_str().unwrap().to_owned(),
                case["text"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn every_text_the_cases_hold_looks_secret() {
    let held = cases("held");
    assert!(held.len() >= 10);
    for (why, text) in held {
        assert!(looks_secret(&text), "{why}: {text}");
    }
}

#[test]
fn no_text_the_cases_let_through_looks_secret() {
    let through = cases("notHeld");
    assert!(through.len() >= 10);
    for (why, text) in through {
        assert!(!looks_secret(&text), "{why}: {text}");
    }
}

#[test]
fn the_text_without_breaks_has_no_white_space_and_none_of_the_characters_that_show_nothing() {
    let text = "a \t\n\u{a0}\u{3000}\u{ad}\u{34f}\u{180e}\u{200b}\u{200f}\u{202a}\u{202e}\u{2060}\u{2064}\u{2066}\u{2069}\u{feff}b";
    assert_eq!(super::without_breaks(text), "ab");
}

#[test]
fn a_run_of_escapes_that_is_no_utf_8_stays_as_it_was_written() {
    assert_eq!(
        super::unhide::percent_decoded("ghp%5F%FFx 100%"),
        "ghp%5F%FFx 100%"
    );
    assert_eq!(
        super::unhide::percent_decoded("ghp%5Fx %e6%97%a5"),
        "ghp_x \u{65e5}"
    );
}
