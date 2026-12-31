use super::*;
use crate::org::Root;
use crate::{AccountKey, Id};
use proptest::prelude::*;
use serde_json::json;

fn org() -> OrgDefinition {
    let alice = Id::parse("alice").unwrap();
    let root = Root::new(alice, AccountKey::from_seed([1; 32]).public());
    OrgDefinition::new(
        Id::parse("acme").unwrap(),
        "Acme".into(),
        root,
        "2026-12-22T12:00:00Z".into(),
    )
}

fn words(before: &Value, after: &Value) -> Vec<String> {
    let mut found = vec![];
    values(&Place::default(), before, after, &mut found);
    found.into_iter().map(|one| one.line).collect()
}

#[test]
fn a_next_version_that_changes_nothing_has_no_words_and_a_label_is_said_before_and_after() {
    let before = org();
    let mut next = before.clone();
    next.version = 2;
    next.prev = Some("ab".repeat(32));
    next.at = "2026-12-22T12:05:00Z".into();
    assert!(draft_words(&before, &next).is_empty());
    next.label = "Acme Inc".into();
    assert_eq!(
        draft_words(&before, &next),
        [r#"label: "Acme" → "Acme Inc""#]
    );
}

#[test]
fn a_list_of_entries_with_ids_is_followed_by_id_and_any_other_list_is_said_whole() {
    let before = json!({ "units": [{ "id": "app", "label": "App", "team": { "node": "https://a.example" } }] });
    let after = json!({ "units": [
        { "id": "web", "label": "Web" },
        { "id": "app", "label": "App", "team": { "node": "https://b.example" } },
    ] });
    assert_eq!(
        words(&before, &after),
        [
            r#"units[app].team.node: "https://a.example" → "https://b.example""#,
            r#"units[web]: add {"id":"web","label":"Web"}"#,
        ]
    );
    assert_eq!(
        words(&after, &before)[1],
        r#"units[web]: remove {"id":"web","label":"Web"}"#
    );
    let before = json!({ "revoked": ["k1"] });
    let after = json!({ "revoked": ["k1", "k2"] });
    assert_eq!(words(&before, &after), [r#"revoked: ["k1"] → ["k1","k2"]"#]);
    let twice = json!({ "units": [{ "id": "a" }, { "id": "a", "x": 1 }] });
    assert_eq!(
        words(&before, &twice).len(),
        2,
        "ids that come twice are said whole"
    );
}

#[test]
fn entries_that_change_places_are_said_and_an_entry_put_between_others_moves_none() {
    let before = json!({ "units": [{ "id": "a" }, { "id": "b" }] });
    let after = json!({ "units": [{ "id": "b" }, { "id": "a" }] });
    assert_eq!(
        words(&before, &after),
        [r#"units: order ["a","b"] → ["b","a"]"#]
    );
    let more = json!({ "units": [{ "id": "a" }, { "id": "c" }, { "id": "b" }] });
    assert_eq!(words(&before, &more), [r#"units[c]: add {"id":"c"}"#]);
    let moved = json!({ "units": [{ "id": "c" }, { "id": "b" }, { "id": "a" }] });
    assert_eq!(
        words(&before, &moved),
        [
            r#"units[c]: add {"id":"c"}"#,
            r#"units: order ["a","b"] → ["b","a"]"#,
        ]
    );
}

#[test]
fn a_key_or_an_id_that_could_read_as_more_of_the_path_is_quoted_and_hidden_characters_are_marks() {
    let before = json!({ "units": [{ "id": "a].label: \"x" }] });
    let after = json!({ "units": [] });
    assert_eq!(
        words(&before, &after),
        [r#"units["a].label: \"x"]: remove {"id":"a].label: \"x"}"#]
    );
    let before = json!({ "label": "a" });
    let after = json!({ "label": "a\u{202e}b" });
    assert_eq!(words(&before, &after), [r#"label: "a" → "a?b""#]);
}

#[test]
fn an_id_of_letters_digits_hyphens_and_underscores_stands_in_a_path_as_it_is() {
    let before = json!({ "units": [{ "id": "web-2_b", "label": "a" }] });
    let after = json!({ "units": [{ "id": "web-2_b", "label": "b" }] });
    assert_eq!(
        words(&before, &after),
        [r#"units[web-2_b].label: "a" → "b""#]
    );
}

fn leaf() -> impl Strategy<Value = Value> {
    prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::from),
        any::<i32>().prop_map(Value::from),
        "[a-c\u{202e}]{0,3}".prop_map(Value::from),
    ]
}

fn value() -> impl Strategy<Value = Value> {
    leaf().prop_recursive(3, 24, 4, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..4).prop_map(Value::Array),
            prop::collection::btree_map("[a-c]{1,2}", inner.clone(), 0..4)
                .prop_map(|map| Value::Object(map.into_iter().collect())),
            prop::collection::btree_map("[a-c]{1,2}", inner, 0..4)
                .prop_map(|map| {
                    let entries = map
                        .into_iter()
                        .map(|(id, value)| json!({ "id": id, "v": value }));
                    entries.collect::<Vec<Value>>()
                })
                .prop_shuffle()
                .prop_map(Value::Array),
        ]
    })
}

proptest! {
    /// A draft has no words only when it changes nothing, and each line is printable.
    #[test]
    fn there_are_words_exactly_when_the_values_differ(before in value(), after in value()) {
        let lines = words(&before, &after);
        prop_assert_eq!(lines.is_empty(), before == after);
        for line in &lines {
            prop_assert_eq!(&printable(line), line);
        }
    }

    /// No change is left out: each key that differs between two objects has a line of its own that names it, whatever else
    /// differs.
    #[test]
    fn every_key_that_differs_has_its_own_line(
        before in prop::collection::btree_map("[a-e]", value(), 0..5),
        after in prop::collection::btree_map("[a-e]", value(), 0..5),
    ) {
        let lines = words(&json!(before), &json!(after));
        let keys: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
        for key in keys {
            if before.get(key) != after.get(key) {
                let named = |line: &String| line.starts_with(&format!("{key}:"))
                    || line.starts_with(&format!("{key}."))
                    || line.starts_with(&format!("{key}["));
                prop_assert!(lines.iter().any(named), "{key} in {lines:?}");
            }
        }
    }
}
