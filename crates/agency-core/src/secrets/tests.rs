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
