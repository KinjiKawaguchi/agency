//! A rule's state: the node compares a measure the plugin gave with the limit the owner set, never the plugin.
use super::{ReadAnswer, RuleKind, RuleSpec};
use crate::target::TargetValue;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use ts_rs::TS;

/// Where a rule stands after a read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RuleState {
    /// The measure is within the limit.
    Ok,
    /// The measure is beyond the limit.
    Broken,
    /// No limit is set and the rule has no default.
    Off,
    /// The read gave no such measure, or there is no read: never shown as kept.
    Unknown,
}

/// The state of `rule` with the owner's `limit` (else the rule's default) against `read` (none when the plugin could
/// not be read). `unknown` is never `ok`: a unit is never shown as keeping a rule that nothing was read for.
pub fn evaluate(
    rule: &RuleSpec,
    limit: Option<&TargetValue>,
    read: Option<&ReadAnswer>,
) -> RuleState {
    let Some(limit) = limit.or(rule.default.as_ref()) else {
        return RuleState::Off;
    };
    let Some(measure) = read.and_then(|read| read.measure(&rule.measure)) else {
        return RuleState::Unknown;
    };
    if holds(rule.kind, compare(measure, limit)) {
        RuleState::Ok
    } else {
        RuleState::Broken
    }
}

/// At most this many names of the items that break a rule are given; the count is of every one.
pub const MAX_BEYOND_SHOWN: usize = 10;

/// The items that break a rule: how many of the measure's items are beyond the limit, and the names of the first
/// `MAX_BEYOND_SHOWN` of them in the order the plugin gave them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Beyond {
    pub count: u32,
    pub items: Vec<String>,
}

/// The items of `read`'s measure for `rule` that do not hold against `limit` (else the rule's default), compared as the
/// measure is, exactly. None when the plugin gave no items or none is beyond the limit: a rule that is broken by the
/// measure as a whole, with no item beyond the limit, names none, and a rule that is not broken names none.
pub fn beyond(
    rule: &RuleSpec,
    limit: Option<&TargetValue>,
    read: Option<&ReadAnswer>,
) -> Option<Beyond> {
    let limit = limit.or(rule.default.as_ref())?;
    let measure = read?.measures.iter().find(|one| one.id == rule.measure)?;
    let names: Vec<&str> = measure
        .items
        .iter()
        .filter(|item| !holds(rule.kind, compare(&item.value, limit)))
        .map(|item| item.name.as_str())
        .collect();
    if names.is_empty() {
        return None;
    }
    Some(Beyond {
        count: u32::try_from(names.len()).unwrap_or(u32::MAX),
        items: names
            .into_iter()
            .take(MAX_BEYOND_SHOWN)
            .map(str::to_owned)
            .collect(),
    })
}

/// Whether a value that compares `order` with the limit keeps a rule of `kind`.
fn holds(kind: RuleKind, order: Ordering) -> bool {
    match kind {
        RuleKind::AtMost => order != Ordering::Greater,
        RuleKind::AtLeast => order != Ordering::Less,
    }
}

/// Two values in their one decimal form, compared exactly: by sign, then by the digits before the point (a longer
/// run is larger, since none has a leading zero), then by the digits after it, as text padded with zeros.
pub(crate) fn compare(a: &TargetValue, b: &TargetValue) -> Ordering {
    let (a_negative, a_whole, a_fraction) = parts(a.as_str());
    let (b_negative, b_whole, b_fraction) = parts(b.as_str());
    match (a_negative, b_negative) {
        (false, true) => return Ordering::Greater,
        (true, false) => return Ordering::Less,
        _ => {}
    }
    let width = a_fraction.len().max(b_fraction.len());
    let magnitude = a_whole
        .len()
        .cmp(&b_whole.len())
        .then_with(|| a_whole.cmp(b_whole))
        .then_with(|| format!("{a_fraction:0<width$}").cmp(&format!("{b_fraction:0<width$}")));
    if a_negative {
        magnitude.reverse()
    } else {
        magnitude
    }
}

/// The sign, the whole digits, and the fraction digits (empty when there is none) of a value in its one form.
fn parts(raw: &str) -> (bool, &str, &str) {
    let (negative, unsigned) = match raw.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, raw),
    };
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    (negative, whole, fraction)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::Id;
    use crate::plugin::{Measure, RuleUnit};

    fn value(raw: &str) -> TargetValue {
        TargetValue::parse(raw).unwrap()
    }

    fn rule(kind: RuleKind, default: Option<&str>) -> RuleSpec {
        RuleSpec {
            id: Id::parse("no-high").unwrap(),
            label: "No high alerts".into(),
            kind,
            measure: Id::parse("high").unwrap(),
            unit: RuleUnit::Count,
            default: default.map(value),
        }
    }

    fn read(measure: &str) -> ReadAnswer {
        ReadAnswer {
            parts: vec![],
            translations: None,
            measures: vec![Measure::new(Id::parse("high").unwrap(), value(measure))],
            numbers: vec![],
            unread: vec![],
            nothing_to_count: vec![],
            counted_elsewhere: vec![],
            no_team_or_repository: vec![],
            shared_repository: vec![],
        }
    }

    #[test]
    fn values_compare_exactly_as_decimals_never_as_floats_or_as_text() {
        let pairs = [
            ("9", "10", Ordering::Less),
            ("10", "9", Ordering::Greater),
            ("0.1", "0.09", Ordering::Greater),
            ("1.5", "1.5", Ordering::Equal),
            ("1.25", "1.3", Ordering::Less),
            ("-1", "0", Ordering::Less),
            ("-1", "2", Ordering::Less),
            ("2", "-1", Ordering::Greater),
            ("0", "-0.5", Ordering::Greater),
            ("-2", "-10", Ordering::Greater),
            ("-0.5", "-0.25", Ordering::Less),
            // Beyond what an f64 tells apart.
            (
                "900000000000000.000001",
                "900000000000000",
                Ordering::Greater,
            ),
        ];
        for (a, b, order) in pairs {
            assert_eq!(compare(&value(a), &value(b)), order, "{a} against {b}");
        }
    }

    #[test]
    fn a_rule_holds_within_its_limit_breaks_beyond_it_and_is_never_ok_without_a_measure() {
        let at_most = rule(RuleKind::AtMost, None);
        assert_eq!(
            evaluate(&at_most, Some(&value("0")), Some(&read("0"))),
            RuleState::Ok
        );
        assert_eq!(
            evaluate(&at_most, Some(&value("0")), Some(&read("1"))),
            RuleState::Broken
        );
        let at_least = rule(RuleKind::AtLeast, None);
        assert_eq!(
            evaluate(&at_least, Some(&value("99.9")), Some(&read("99.9"))),
            RuleState::Ok
        );
        assert_eq!(
            evaluate(&at_least, Some(&value("99.9")), Some(&read("99.89"))),
            RuleState::Broken
        );

        assert_eq!(
            evaluate(&at_most, None, Some(&read("0"))),
            RuleState::Off,
            "no limit, no default"
        );
        let defaulted = rule(RuleKind::AtMost, Some("7"));
        assert_eq!(
            evaluate(&defaulted, None, Some(&read("8"))),
            RuleState::Broken,
            "the default"
        );
        assert_eq!(
            evaluate(&defaulted, Some(&value("9")), Some(&read("8"))),
            RuleState::Ok,
            "the owner's limit wins"
        );

        assert_eq!(
            evaluate(&at_most, Some(&value("0")), None),
            RuleState::Unknown,
            "nothing read"
        );
        let other = ReadAnswer {
            parts: vec![],
            translations: None,
            measures: vec![],
            numbers: vec![],
            unread: vec![],
            nothing_to_count: vec![],
            counted_elsewhere: vec![],
            no_team_or_repository: vec![],
            shared_repository: vec![],
        };
        assert_eq!(
            evaluate(&at_most, Some(&value("0")), Some(&other)),
            RuleState::Unknown,
            "no such measure"
        );
    }
}
