//! The latest figure of each KPI that a team's plan aims at, handed to the team's runtime with `view` (docs/protocol.md,
//! "Figures for a team's harness"). The org definition says which KPIs a team may be shown (`Kpi::shown_to_teams`); the
//! numbers are the owner's and stay on the node, except for the one latest number of a KPI that is marked so, for a
//! team whose plan aims at it.
use crate::ids::Id;
use crate::observation::{Source, MAX_VALUE};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a runtime lists in `Describe::features` when it takes `figures` with `view`. The node sends none to a runtime that
/// does not list it.
pub const FIGURES_FEATURE: &str = "figures";

/// The most entries a `figures` list holds.
pub const MOST_FIGURES: usize = 200;

/// One KPI's entry. Three shapes, by which fields are there:
/// - `kpi`, `value`, `at`, `source`: the latest number of the KPI, which the team may see;
/// - `kpi` and `withheld: true`: the org's definition does not mark the KPI as shown to teams, so no number is sent;
/// - `kpi` alone: the KPI is shown to the team and no number has been entered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct KpiFigure {
    pub kpi: Id,
    /// The number as decimal text, in the KPI's own unit (the form `targets` use).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// The start of the day the number is of, in UTC, to the second.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// How the number was taken: `manual`, or the name of the connector, as a short name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>")]
    pub withheld: bool,
}

impl KpiFigure {
    /// A number the team may see. `value` is `decimal_text` of the number, and `date` the `YYYY-MM-DD` day it is of.
    pub fn measured(kpi: Id, value: String, date: &str, source: &Source) -> Self {
        Self {
            kpi,
            value: Some(value),
            at: Some(format!("{date}T00:00:00Z")),
            source: Some(source_name(source)),
            withheld: false,
        }
    }

    /// A KPI the definition does not mark as shown to teams.
    pub fn withheld(kpi: Id) -> Self {
        Self {
            kpi,
            value: None,
            at: None,
            source: None,
            withheld: true,
        }
    }

    /// A KPI that is shown to the team and has no number.
    pub fn unmeasured(kpi: Id) -> Self {
        Self {
            kpi,
            value: None,
            at: None,
            source: None,
            withheld: false,
        }
    }
}

/// A number as the decimal text a `targets` value and a figure hold: at most five places after the point, none of them a
/// trailing zero, at most 15 digits before it. `None` for a number that has no such text (not finite, or of 1e15 or more).
pub fn decimal_text(number: f64) -> Option<String> {
    if !number.is_finite() || number.abs() >= MAX_VALUE {
        return None;
    }
    let text = format!("{number:.5}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    Some(match trimmed {
        "" | "-" | "-0" => "0".to_owned(),
        other => other.to_owned(),
    })
}

/// How a number was taken: `manual` when the owner typed it, and `connector` when a connector brought it. A connector's
/// own name is never sent, since the name the owner gave it can be an address or a key, and no look of a text tells a
/// name from one.
pub fn source_name(source: &Source) -> String {
    match source {
        Source::Manual => "manual",
        Source::Connector { .. } => "connector",
    }
    .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_written_as_the_decimal_text_a_target_holds() {
        for (number, text) in [
            (41.5, "41.5"),
            (90.0, "90"),
            (0.0, "0"),
            (-0.0, "0"),
            (-12.25, "-12.25"),
            (0.1 + 0.2, "0.3"),
            (123456.789012, "123456.78901"),
            (0.000001, "0"),
            (999_999_999_999_999.0, "999999999999999"),
        ] {
            assert_eq!(decimal_text(number).as_deref(), Some(text), "{number}");
        }
        for number in [f64::NAN, f64::INFINITY, 1e15, -1e15] {
            assert_eq!(decimal_text(number), None, "{number}");
        }
    }

    #[test]
    fn a_source_is_manual_or_a_connector_and_never_the_name_the_owner_gave_it() {
        let connector = |name: &str| Source::Connector { name: name.into() };
        assert_eq!(source_name(&Source::Manual), "manual");
        for name in ["analytics-export", "https://example.com/k", "key=abc", ""] {
            assert_eq!(source_name(&connector(name)), "connector", "{name}");
        }
    }

    #[test]
    fn an_entry_is_written_in_one_of_three_shapes() {
        let id = |text: &str| Id::try_from(text.to_owned()).unwrap();
        let measured = KpiFigure::measured(
            id("activation"),
            "41.5".into(),
            "2026-12-18",
            &Source::Manual,
        );
        assert_eq!(
            serde_json::to_value(&measured).unwrap(),
            serde_json::json!({ "kpi": "activation", "value": "41.5", "at": "2026-12-18T00:00:00Z", "source": "manual" })
        );
        assert_eq!(
            serde_json::to_value(KpiFigure::withheld(id("revenue"))).unwrap(),
            serde_json::json!({ "kpi": "revenue", "withheld": true })
        );
        assert_eq!(
            serde_json::to_value(KpiFigure::unmeasured(id("latency"))).unwrap(),
            serde_json::json!({ "kpi": "latency" })
        );
    }
}
