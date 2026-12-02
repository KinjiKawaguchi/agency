//! A unit's targets (docs/protocol.md, "A unit's targets"): a value that a KPI of the org should reach by a deadline,
//! signed into the definition by the root key. Of a KPI, a target is the only figure the definition holds; what the
//! org measures stays on the owner's node.
use crate::ids::{Id, IdError};
use crate::timestamp::Date;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use ts_rs::TS;

/// At most this many targets in one unit (one per KPI, and an org has at most 100 KPIs).
pub const MAX_TARGETS_PER_UNIT: usize = 100;
/// At most this many targets in an org.
pub const MAX_TARGETS: usize = 1000;
/// The most digits before the point, and after it.
const MAX_WHOLE_DIGITS: usize = 15;
const MAX_FRACTION_DIGITS: usize = 6;

/// `units[].targets[]`: the KPI, the value it should reach, and by when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Target {
    /// The id of a KPI the definition lists.
    pub kpi: Id,
    pub value: TargetValue,
    /// The deadline: a calendar date, with no time and no time zone.
    pub by: Date,
}

impl Target {
    pub fn new(kpi: Id, value: TargetValue, by: Date) -> Self {
        Self { kpi, value, by }
    }
}

/// A target's value, in the KPI's own unit, as a decimal text with one form only: an optional `-`, 1 to 15 digits
/// with no leading zero (`0` itself is allowed), and an optional `.` with 1 to 6 digits that do not end in `0`. Never a
/// JSON number, whose text with a fraction is not one: the definition is signed as canonical JSON.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(try_from = "String", into = "String")]
#[ts(export, type = "string")]
pub struct TargetValue(String);

impl TargetValue {
    pub fn parse(raw: &str) -> Result<Self, IdError> {
        if is_one_form(raw) {
            Ok(Self(raw.to_owned()))
        } else {
            Err(IdError(format!(
                "not a target value (digits, an optional - and an optional fraction, in one form): {raw}"
            )))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_one_form(raw: &str) -> bool {
    let unsigned = raw.strip_prefix('-').unwrap_or(raw);
    let (whole, fraction) = match unsigned.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (unsigned, None),
    };
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let whole_ok = digits(whole)
        && whole.len() <= MAX_WHOLE_DIGITS
        && (whole == "0" || !whole.starts_with('0'));
    let fraction_ok = fraction.is_none_or(|fraction| {
        digits(fraction) && fraction.len() <= MAX_FRACTION_DIGITS && !fraction.ends_with('0')
    });
    let negative_zero = raw.starts_with('-') && whole == "0" && fraction.is_none();
    whole_ok && fraction_ok && !negative_zero
}

impl TryFrom<String> for TargetValue {
    type Error = IdError;
    fn try_from(raw: String) -> Result<Self, Self::Error> {
        Self::parse(&raw)
    }
}

impl From<TargetValue> for String {
    fn from(value: TargetValue) -> Self {
        value.0
    }
}

/// The targets of a definition written in units: each names a KPI the definition lists, once in its unit, and the
/// limits hold.
pub(crate) fn validate(definition: &crate::org::OrgDefinition) -> Result<(), String> {
    let kpis: HashSet<&Id> = definition.kpis.iter().map(|kpi| &kpi.id).collect();
    let mut count = 0;
    for unit in &definition.units {
        if unit.targets.len() > MAX_TARGETS_PER_UNIT {
            return Err(format!(
                "unit {} has more than {MAX_TARGETS_PER_UNIT} targets",
                unit.id
            ));
        }
        let mut seen = HashSet::new();
        for target in &unit.targets {
            if !kpis.contains(&target.kpi) {
                return Err(format!(
                    "unit {} has a target for {}, which the org does not measure",
                    unit.id, target.kpi
                ));
            }
            if !seen.insert(&target.kpi) {
                return Err(format!(
                    "unit {} has two targets for {}",
                    unit.id, target.kpi
                ));
            }
        }
        count += unit.targets.len();
    }
    if count > MAX_TARGETS {
        return Err(format!("an org has at most {MAX_TARGETS} targets"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_has_one_form_only() {
        for good in [
            "0",
            "41.5",
            "-3",
            "-0.25",
            "1000000",
            "999999999999999",
            "0.000001",
        ] {
            assert!(TargetValue::parse(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "-",
            "-0",
            "+3",
            "41.50",
            "41.",
            ".5",
            "05",
            "00",
            "1e3",
            " 41.5",
            "41.5 ",
            "4,5",
            "1.0",
            "0.0000001",
            "1000000000000000",
            "NaN",
            "Infinity",
            "--1",
            "1.2.3",
        ] {
            assert!(TargetValue::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_value_is_a_string_on_the_wire_never_a_number() {
        let target = Target::new(
            Id::parse("activation").unwrap(),
            TargetValue::parse("41.5").unwrap(),
            Date::parse("2027-03-31").unwrap(),
        );
        assert_eq!(
            serde_json::to_value(&target).unwrap(),
            serde_json::json!({ "kpi": "activation", "value": "41.5", "by": "2027-03-31" })
        );
        let number: Result<Target, _> = serde_json::from_value(
            serde_json::json!({ "kpi": "activation", "value": 41.5, "by": "2027-03-31" }),
        );
        assert!(number.is_err(), "a JSON number is refused");
        let extra: Result<Target, _> = serde_json::from_value(
            serde_json::json!({ "kpi": "activation", "value": "41.5", "by": "2027-03-31", "note": "x" }),
        );
        assert!(
            extra.is_err(),
            "a field the protocol does not name is refused"
        );
    }
}
