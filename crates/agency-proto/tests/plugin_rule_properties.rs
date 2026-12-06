//! A property over generated measures and limits ("Plugins" in docs/protocol.md, "What a broken rule does"; agency#1944):
//! **the node compares a measure with a limit as exact decimals, and a rule nothing was read for is never `ok`.**
//!
//! What is generated: values in `TargetValue`'s one form (an optional `-`, up to 15 whole digits, up to 6 fraction
//! digits), as a count of millionths, so that the oracle is an exact integer comparison, never a float or the text;
//! pairs close to each other (a millionth apart, equal, one a power of ten of the other) as often as far ones.
//! `atMost` holds exactly when the measure is not above the limit, `atLeast` when it is not below; a limit the owner set
//! comes before the rule's default; with neither the rule is `off`; with no such measure, or no read, it is `unknown`.
//!
//! What is assumed: `TargetValue::parse` takes exactly the one form (its own tests).
use agency_proto::plugin::{
    evaluate, Measure, ReadAnswer, RuleKind, RuleSpec, RuleState, RuleUnit,
};
use agency_proto::target::TargetValue;
use agency_proto::Id;
use proptest::prelude::*;

const MILLION: i128 = 1_000_000;
/// The largest value of the one form, in millionths: 15 nines, a point, 6 nines.
const LARGEST: i128 = 10i128.pow(21) - 1;

/// The one form of `millionths` / 1,000,000.
fn text(millionths: i128) -> String {
    let sign = if millionths < 0 { "-" } else { "" };
    let whole = millionths.abs() / MILLION;
    let fraction = format!("{:06}", millionths.abs() % MILLION);
    let fraction = fraction.trim_end_matches('0');
    if fraction.is_empty() {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{fraction}")
    }
}

fn value(millionths: i128) -> TargetValue {
    TargetValue::parse(&text(millionths)).unwrap()
}

/// A value anywhere, or a whole number, or one with a short fraction.
fn millionths() -> impl Strategy<Value = i128> {
    prop_oneof![
        -LARGEST..=LARGEST,
        (-999_999_999i128..=999_999_999).prop_map(|whole| whole * MILLION),
        (-99_999i128..=99_999, 0i128..10)
            .prop_map(|(whole, tenth)| whole * MILLION + tenth * 100_000),
    ]
}

/// A pair: two values, or a value and one near it.
fn pair() -> impl Strategy<Value = (i128, i128)> {
    let near = (millionths(), -2i128..=2, 0u32..=3).prop_map(|(a, step, power)| {
        let b = (a + step * 10i128.pow(power)).clamp(-LARGEST, LARGEST);
        (a, b)
    });
    let scaled = (-99_999i128..=99_999, 1u32..=6).prop_map(|(a, power)| (a, a * 10i128.pow(power)));
    prop_oneof![(millionths(), millionths()), near, scaled]
}

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn rule(kind: RuleKind, default: Option<i128>) -> RuleSpec {
    RuleSpec {
        id: id("r"),
        label: "R".into(),
        kind,
        measure: id("m"),
        unit: RuleUnit::Count,
        default: default.map(value),
    }
}

fn read(measure: Option<i128>) -> ReadAnswer {
    ReadAnswer {
        parts: vec![],
        measures: measure
            .map(|one| Measure {
                id: id("m"),
                value: value(one),
            })
            .into_iter()
            .collect(),
    }
}

fn kind() -> impl Strategy<Value = RuleKind> {
    prop_oneof![Just(RuleKind::AtMost), Just(RuleKind::AtLeast)]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    #[test]
    fn a_rule_holds_exactly_as_the_exact_decimals_compare((measure, limit) in pair(), kind in kind()) {
        prop_assert_eq!(value(measure).as_str().to_owned(), text(measure), "the one form round-trips");
        let holds = match kind {
            RuleKind::AtMost => measure <= limit,
            RuleKind::AtLeast => measure >= limit,
        };
        let expected = if holds { RuleState::Ok } else { RuleState::Broken };
        let state = evaluate(&rule(kind, None), Some(&value(limit)), Some(&read(Some(measure))));
        prop_assert_eq!(state, expected, "{} {:?} {}", text(measure), kind, text(limit));
    }

    #[test]
    fn the_owners_limit_comes_before_the_default_and_with_neither_the_rule_is_off(
        (measure, limit) in pair(),
        default in proptest::option::of(millionths()),
        is_set in any::<bool>(),
        kind in kind(),
    ) {
        let owners = is_set.then(|| value(limit));
        let state = evaluate(&rule(kind, default), owners.as_ref(), Some(&read(Some(measure))));
        let in_force = if is_set { Some(limit) } else { default };
        let expected = match in_force {
            None => RuleState::Off,
            Some(limit) => {
                let holds = match kind {
                    RuleKind::AtMost => measure <= limit,
                    RuleKind::AtLeast => measure >= limit,
                };
                if holds { RuleState::Ok } else { RuleState::Broken }
            }
        };
        prop_assert_eq!(state, expected);
    }

    #[test]
    fn a_rule_nothing_was_read_for_is_unknown_never_ok(
        limit in millionths(),
        default in proptest::option::of(millionths()),
        is_read in any::<bool>(),
        kind in kind(),
    ) {
        let answer = read(None);
        let state = evaluate(&rule(kind, default), Some(&value(limit)), is_read.then_some(&answer));
        prop_assert_eq!(state, RuleState::Unknown);
    }
}
