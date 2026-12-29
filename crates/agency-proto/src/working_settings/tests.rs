use super::*;
use proptest::prelude::*;
use serde_json::json;

fn one(name: &str, value: Value) -> WorkingSettings {
    WorkingSettings::from([(name.to_owned(), value)])
}

#[test]
fn sections_of_any_shape_the_node_does_not_read_are_taken() {
    let settings = WorkingSettings::from([
        (
            "storyPoints".to_owned(),
            json!({ "scale": [1, 2, 3, 5, 8] }),
        ),
        (
            "staffing".to_owned(),
            json!({ "reviewers": 2, "names": ["alice", "bob"] }),
        ),
        ("alerts".to_owned(), json!(true)),
        ("ticket-sessions".to_owned(), json!("off")),
        (
            "thresholds".to_owned(),
            json!({ "minus": -MAX_SAFE_INTEGER, "plus": MAX_SAFE_INTEGER }),
        ),
    ]);
    assert_eq!(check_working_settings(&settings), Ok(()));
    assert_eq!(check_working_settings(&WorkingSettings::new()), Ok(()));
}

#[test]
fn a_section_name_is_a_short_token_with_a_lowercase_letter_first() {
    for good in [
        "a",
        "storyPoints",
        "ticket-sessions",
        "dispatch_v2",
        &"a".repeat(40),
    ] {
        assert!(
            check_working_settings(&one(good, json!(1))).is_ok(),
            "{good}"
        );
    }
    for bad in [
        "",
        "Story",
        "1st",
        "-a",
        "a b",
        "a.b",
        "äb",
        &"a".repeat(41),
    ] {
        assert!(
            check_working_settings(&one(bad, json!(1))).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn a_null_a_fraction_or_a_number_past_what_every_reader_holds_is_refused() {
    let refused = [
        json!(null),
        json!({ "a": null }),
        json!([1, null]),
        json!(1.5),
        json!(1.0),
        json!(MAX_SAFE_INTEGER + 1),
        json!(-MAX_SAFE_INTEGER - 1),
        json!(u64::MAX),
    ];
    for value in refused {
        assert!(
            check_working_settings(&one("a", value.clone())).is_err(),
            "{value}"
        );
    }
}

/// The limits are the numbers docs/protocol.md gives ("A team's working settings"): every node refuses the same versions
/// only while each holds the same number, so they are written out here, not read from the constants.
#[test]
fn the_limits_are_the_ones_the_protocol_states() {
    let sections = |count: usize| -> WorkingSettings {
        (0..count).map(|n| (format!("s{n}"), json!(n))).collect()
    };
    assert!(check_working_settings(&sections(32)).is_ok());
    assert!(check_working_settings(&sections(33)).is_err());

    let nested = |depth: usize| (1..depth).fold(json!(1), |inner, _| json!([inner]));
    assert!(check_working_settings(&one("a", nested(8))).is_ok());
    assert!(check_working_settings(&one("a", nested(9))).is_err());
    let keyed = |depth: usize| (1..depth).fold(json!(1), |inner, _| json!({ "in": inner }));
    assert!(check_working_settings(&one("a", keyed(8))).is_ok());
    assert!(check_working_settings(&one("a", keyed(9))).is_err());

    // `{"a":"…"}` is 8 bytes around the text.
    assert!(check_working_settings(&one("a", json!("x".repeat(16_384 - 8)))).is_ok());
    assert!(check_working_settings(&one("a", json!("x".repeat(16_384 - 7)))).is_err());
}

fn any_value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(Value::from),
        any::<u64>().prop_map(Value::from),
        any::<f64>()
            .prop_map(|x| serde_json::Number::from_f64(x).map_or(Value::Null, Value::Number)),
        ".{0,8}".prop_map(Value::String),
    ];
    leaf.prop_recursive(10, 64, 4, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..4).prop_map(Value::Array),
            prop::collection::btree_map("[a-z]{0,3}", inner, 0..4)
                .prop_map(|members| Value::Object(members.into_iter().collect())),
        ]
    })
}

fn has_null_or_unsafe_number(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Number(number) => number
            .as_i64()
            .is_none_or(|whole| whole.unsigned_abs() > MAX_SAFE_INTEGER.unsigned_abs()),
        Value::Array(items) => items.iter().any(has_null_or_unsafe_number),
        Value::Object(members) => members.values().any(has_null_or_unsafe_number),
        Value::Bool(_) | Value::String(_) => false,
    }
}

proptest! {
    /// Property: settings the node takes are the same settings after they are signed and read back, on any node: their
    /// canonical JSON, parsed again, is the same value and writes the same bytes. Bounds: values up to 10 deep with up
    /// to 4 members each. Assumed: serde_json parses what it writes.
    #[test]
    fn taken_settings_are_the_same_after_a_round_trip(value in any_value()) {
        let settings = one("a", value);
        if check_working_settings(&settings).is_ok() {
            let written = crate::canonical::canonical_of(&settings).unwrap();
            let read: WorkingSettings = serde_json::from_str(&written).unwrap();
            prop_assert_eq!(&read, &settings);
            prop_assert_eq!(crate::canonical::canonical_of(&read).unwrap(), written);
        }
    }

    /// Property: a value with a null or a number that is not a whole one within plus or minus 2^53 - 1, at any depth,
    /// is refused, so no reader of another language writes it otherwise.
    #[test]
    fn a_null_or_an_unsafe_number_at_any_depth_is_refused(value in any_value()) {
        if has_null_or_unsafe_number(&value) {
            prop_assert!(check_working_settings(&one("a", value)).is_err());
        }
    }
}
