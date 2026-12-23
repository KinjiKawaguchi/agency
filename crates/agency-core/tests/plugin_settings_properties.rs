//! A property over generated descriptions, settings and limits ("Plugins" in docs/protocol.md, "SettingSpec"; agency#1944):
//! **`plugins::fits` takes exactly the settings and limits the description takes, and its refusal never words a value.**
//! `fits` is what `PUT` of an attachment checks (400), what stops the node from starting for an entry of `config.json`,
//! and what makes a kept attachment `settingsChanged` after a later `describe`; so a setting is never sent that the
//! current describe does not take.
//!
//! What is generated: descriptions of up to four settings of every kind (a `choice` with one to three choices) and up
//! to three rules; settings that name those and others, with values of every shape; limits that name those rules and
//! others, some twice. The texts are taken from a list whose each entry says, by the protocol's words and not by the
//! code, whether it is a `text` (one line of at most 200 characters with no hidden character) and whether it is a `url`
//! (`https`, a host, no user information, at most 2,048 characters, no white space): that list is the oracle.
//!
//! What is assumed: `printable` (agency-proto) is what turns a hidden character into `?`; the list holds hidden
//! characters it is known to change, and none it keeps.
use agency_core::plugins::fits;
use agency_proto::plugin::{
    Description, RuleKind, RuleLimit, RuleSpec, RuleUnit, SettingKind, SettingSpec, SettingValue,
};
use agency_proto::target::TargetValue;
use agency_proto::Id;
use proptest::prelude::*;
use proptest::sample::select;
use std::collections::BTreeMap;

/// A text no word of a refusal may hold.
const MARKER: &str = "valuemarker";

/// A text, and whether it is a `text` and a `url` by the protocol's words.
#[derive(Clone, Debug)]
struct Sample {
    text: String,
    is_text: bool,
    is_url: bool,
}

fn sample(text: impl Into<String>, is_text: bool, is_url: bool) -> Sample {
    Sample {
        text: text.into(),
        is_text,
        is_url,
    }
}

fn samples() -> Vec<Sample> {
    let long_url = format!(
        "https://example.org/{}",
        "a".repeat(2_048 - "https://example.org/".len())
    );
    vec![
        sample("ok", true, false),
        sample(MARKER, true, false),
        sample("", true, false),
        sample("x", true, false),
        sample("y", true, false),
        sample("a".repeat(200), true, false),
        sample("a".repeat(201), false, false),
        sample("left\u{202e}right", false, false),
        sample("bell\u{7}", false, false),
        sample("zero\u{200b}width", false, false),
        sample("https://example.org/path", true, true),
        sample("https://example.org:8443?q=1", true, true),
        sample(format!("https://{MARKER}.example"), true, true),
        sample("https://user@example.org", true, false),
        sample("http://example.org", true, false),
        sample("https://", true, false),
        sample("https://exa mple.org", true, false),
        sample("https://example.org/\u{202e}", false, false),
        sample(long_url.clone(), false, true),
        sample(format!("{long_url}a"), false, false),
    ]
}

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

const SETTING_NAMES: [&str; 5] = ["a", "b", "c", "d", "e"];
const RULE_IDS: [&str; 4] = ["r1", "r2", "r3", "r4"];
const CHOICES: [&str; 3] = ["x", "y", "z"];

fn kind() -> impl Strategy<Value = SettingKind> {
    select(vec![
        SettingKind::Text,
        SettingKind::Integer,
        SettingKind::Lines,
        SettingKind::Url,
        SettingKind::Choice,
    ])
}

fn spec(name: &'static str) -> impl Strategy<Value = SettingSpec> {
    (
        kind(),
        proptest::sample::subsequence(CHOICES.to_vec(), 1..=3),
    )
        .prop_map(move |(kind, choices)| SettingSpec {
            name: id(name),
            label: name.to_uppercase(),
            kind,
            choices: (kind == SettingKind::Choice)
                .then(|| choices.iter().map(|one| (*one).to_owned()).collect()),
            default: None,
        })
}

fn rule(rule_id: &str) -> RuleSpec {
    RuleSpec {
        id: id(rule_id),
        label: rule_id.to_uppercase(),
        kind: RuleKind::AtMost,
        measure: id("m"),
        unit: RuleUnit::Count,
        default: None,
    }
}

fn description() -> impl Strategy<Value = Description> {
    let settings = proptest::sample::subsequence(SETTING_NAMES[..4].to_vec(), 0..=4)
        .prop_flat_map(|names| names.into_iter().map(spec).collect::<Vec<_>>());
    let rules = proptest::sample::subsequence(RULE_IDS[..3].to_vec(), 0..=3);
    (settings, rules).prop_map(|(settings, rules)| Description {
        plugins: vec!["agency-plugin/1".into()],
        version: None,
        settings,
        rules: rules.into_iter().map(rule).collect(),
        outputs: vec![],
    })
}

/// A value, and the samples it was made of (none for an integer).
#[derive(Clone, Debug)]
enum Made {
    Integer(i64),
    Text(Sample),
    Lines(Vec<Sample>),
}

fn made() -> impl Strategy<Value = Made> {
    let integer = prop_oneof![
        select(vec![
            0,
            999_999_999,
            -999_999_999,
            1_000_000_000,
            -1_000_000_000,
            i64::MIN,
            i64::MAX
        ]),
        any::<i64>(),
        -2_000_000_000i64..2_000_000_000,
    ];
    prop_oneof![
        integer.prop_map(Made::Integer),
        select(samples()).prop_map(Made::Text),
        prop_oneof![
            proptest::collection::vec(select(samples()), 0..4),
            (49usize..=51).prop_map(|count| vec![sample("ok", true, false); count]),
        ]
        .prop_map(Made::Lines),
    ]
}

fn value_of(made: &Made) -> SettingValue {
    match made {
        Made::Integer(number) => SettingValue::Integer(*number),
        Made::Text(one) => SettingValue::Text(one.text.clone()),
        Made::Lines(lines) => {
            SettingValue::Lines(lines.iter().map(|one| one.text.clone()).collect())
        }
    }
}

/// Whether `spec` takes `made`, by the protocol's words.
fn takes(spec: &SettingSpec, made: &Made) -> bool {
    match (spec.kind, made) {
        (SettingKind::Integer, Made::Integer(number)) => number.unsigned_abs() <= 999_999_999,
        (SettingKind::Text, Made::Text(one)) => one.is_text,
        (SettingKind::Url, Made::Text(one)) => one.is_url,
        (SettingKind::Choice, Made::Text(one)) => spec
            .choices
            .iter()
            .flatten()
            .any(|choice| *choice == one.text),
        (SettingKind::Lines, Made::Lines(lines)) => {
            lines.len() <= 50 && lines.iter().all(|one| one.is_text)
        }
        _ => false,
    }
}

fn limit(rule_id: &str) -> RuleLimit {
    RuleLimit {
        rule: id(rule_id),
        limit: TargetValue::parse("3").unwrap(),
    }
}

fn case() -> impl Strategy<Value = (Description, Vec<(&'static str, Made)>, Vec<&'static str>)> {
    let settings = proptest::collection::btree_map(select(SETTING_NAMES.to_vec()), made(), 0..4)
        .prop_map(|map| map.into_iter().collect::<Vec<_>>());
    let limits = proptest::collection::vec(select(RULE_IDS.to_vec()), 0..4);
    (description(), settings, limits)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    #[test]
    fn fits_takes_exactly_what_the_description_takes_and_words_no_value((description, settings, limits) in case()) {
        let taken_settings = settings.iter().all(|(name, made)| {
            description.settings.iter().find(|spec| spec.name.as_str() == *name).is_some_and(|spec| takes(spec, made))
        });
        let mut seen = Vec::new();
        let taken_limits = limits.iter().all(|rule_id| {
            let is_new = !seen.contains(rule_id);
            seen.push(*rule_id);
            is_new && description.rules.iter().any(|rule| rule.id.as_str() == *rule_id)
        });
        let values: BTreeMap<String, SettingValue> =
            settings.iter().map(|(name, made)| ((*name).to_owned(), value_of(made))).collect();
        let limited: Vec<RuleLimit> = limits.iter().map(|rule_id| limit(rule_id)).collect();

        let answered = fits(&description, &values, &limited);
        prop_assert_eq!(answered.is_ok(), taken_settings && taken_limits, "{:?}", answered);
        if let Err(words) = answered {
            prop_assert!(!words.contains(MARKER), "the refusal words a value: {}", words);
        }
    }
}
