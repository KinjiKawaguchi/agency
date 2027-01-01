//! Property: a change keeps its words whatever else its version changes. Each of the changes below is made alone and
//! then with any others of them: what was said of it alone is still said, and the prompt still names it if it leads.
//! Bounds: the changes listed here, each at a place of its own, on one small org.
use super::complete_tests::{definition, key, read, set};
use super::{describe, every_change_with_fields, lead_rank, UNNAMED_WORDS};
use agency_proto::history::HistoryChange;
use proptest::prelude::*;
use proptest::sample::subsequence;
use serde_json::{json, Value};

/// The object a change is made in, the field, and what it becomes.
pub(super) fn changes() -> Vec<(&'static str, &'static str, Value)> {
    let seat = json!([{ "id": "designer", "label": "Designer" }]);
    let external = json!([{ "id": "vendor", "label": "Vendor", "relays": ["alice"] }]);
    let kpi = json!([{ "id": "speed", "label": "Speed", "kind": "product", "unit": "count", "goodWhen": "higher" }]);
    let target = json!([{ "kpi": "speed", "value": "3", "by": "2026-12-31" }]);
    let talk = json!({ "custody": ["hardware", "browser"] });
    vec![
        ("", "label", json!("Acme Two")),
        ("", "revoked", json!([key(7)])),
        ("", "seats", seat),
        ("", "externals", external),
        ("", "kpis", kpi),
        ("", "retiredAgents", json!(["worker"])),
        ("", "head", json!("scout")),
        ("/people/0", "label", json!("Alicia")),
        ("/nodes/0", "label", json!("Server")),
        ("/nodes/0", "runtime", json!("acme-runtime")),
        ("/units/0", "targets", target),
        ("/units/0/team", "talk", talk),
        ("/units/0/team", "owner", json!("alice")),
        ("/units/0/team", "practices", json!("Write tests first.")),
        ("/units/1", "label", json!("Quality")),
        ("/units/1", "weeklyBudgetUsd", json!(10)),
        ("/root", "recovery", key(5)),
        ("/root", "sequencer", key(8)),
        ("/root/agentDelegations/0", "units", json!(["qa"])),
        ("/root/agentDelegations/0", "wholeSubtree", json!(true)),
        ("/root/agentDelegations/0", "externals", json!(["vendor"])),
        (
            "/root/agentDelegations/0",
            "until",
            json!("2027-01-01T00:00:00Z"),
        ),
        ("/root/agentDelegations/0", "perHour", json!(3)),
        ("/people/0", "role", json!("answerer")),
        ("/people/0", "askAbout", json!(["billing"])),
    ]
}

/// The words of `said` that say what `alone` says. The changes of one key stand in one sentence, term by term, with the
/// kinds of its reach listed together.
fn saying<'a>(alone: &str, said: &'a [(String, HistoryChange)]) -> Option<&'a str> {
    let is_same_key = |words: &str| {
        let Some((of_key, terms)) = alone.split_once(": ") else {
            return false;
        };
        of_key.starts_with("change the key of")
            && words.split_once(": ").is_some_and(|(key, all)| {
                key == of_key
                    && terms
                        .split(", ")
                        .all(|term| all.contains(term.trim_start_matches("reaching ")))
            })
    };
    said.iter()
        .map(|(words, _)| words.as_str())
        .find(|words| *words == alone || is_same_key(words))
}

proptest! {
    #[test]
    fn a_change_keeps_its_words_beside_any_others(
        chosen in subsequence(changes(), 1..=changes().len())
    ) {
        let base = definition();
        let before = read(&base);
        let mut all = base.clone();
        for (at, field, value) in &chosen {
            set(&mut all, at, field, value);
        }
        let after = read(&all);
        let said = every_change_with_fields(&before, &after);
        let prompt = describe(Some(&before), &after);
        for (at, field, value) in &chosen {
            let mut one = base.clone();
            set(&mut one, at, field, value);
            let alone = every_change_with_fields(&before, &read(&one));
            prop_assert!(!alone.is_empty(), "{}/{} changes nothing", at, field);
            for (words, fields) in alone {
                prop_assert!(words != UNNAMED_WORDS, "{}/{} has no words", at, field);
                let kept = saying(&words, &said);
                prop_assert!(kept.is_some(), "{words} is lost: {said:?}");
                if lead_rank(&fields).is_some() {
                    prop_assert!(prompt.contains(kept.unwrap_or_default()), "{words} is not named: {prompt}");
                }
            }
        }
    }
}
