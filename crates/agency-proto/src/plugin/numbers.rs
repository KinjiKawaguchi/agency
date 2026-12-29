//! The numbers a plugin can give day by day ("Numbers" under "Plugins" in docs/protocol.md): the outputs its
//! `describe` declares, and the numbers of them that a `read` answers.
use super::MAX_LABEL;
use crate::ids::Id;
use crate::outcome::KpiUnit;
use crate::target::TargetValue;
use crate::timestamp::Date;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use ts_rs::TS;

/// At most this many outputs a plugin declares.
pub const MAX_OUTPUTS: usize = 20;
/// At most this many numbers in one answer: more than a month of days for every output.
pub const MAX_NUMBERS: usize = 1000;

/// A number a plugin can give for each day, in the unit a KPI that takes it has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OutputSpec {
    pub id: Id,
    pub label: String,
    #[serde(flatten)]
    #[ts(flatten)]
    pub unit: KpiUnit,
}

/// One day's number of one output. `date` is a calendar day of the node, whose `today` the read request says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PluginNumber {
    pub output: Id,
    pub date: Date,
    pub value: TargetValue,
}

/// At most `MAX_OUTPUTS` outputs, each id once, each label 1 to `MAX_LABEL` characters.
pub(super) fn check_outputs(outputs: &[OutputSpec]) -> Result<(), String> {
    if outputs.len() > MAX_OUTPUTS {
        return Err(format!("more than {MAX_OUTPUTS} outputs"));
    }
    let mut ids = HashSet::new();
    for output in outputs {
        if !(1..=MAX_LABEL).contains(&output.label.chars().count()) {
            return Err(format!(
                "an output's label is not 1 to {MAX_LABEL} characters"
            ));
        }
        if !ids.insert(&output.id) {
            return Err("an output is named twice".into());
        }
    }
    Ok(())
}

/// Whether no output has two numbers for one day.
pub(super) fn is_one_a_day(numbers: &[PluginNumber]) -> bool {
    let mut seen = HashSet::new();
    numbers
        .iter()
        .all(|number| seen.insert((&number.output, &number.date)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::{read_answer, read_describe, BadAnswer};

    fn described(outputs: &str) -> Result<Vec<OutputSpec>, BadAnswer> {
        let raw = format!(
            r#"{{"plugins":["agency-plugin/1"],"settings":[],"rules":[],"outputs":{outputs}}}"#
        );
        read_describe(raw.as_bytes(), &[]).map(|description| description.outputs)
    }

    fn outputs(count: usize) -> String {
        let all: Vec<String> = (0..count)
            .map(|n| format!(r#"{{"id":"o{n}","label":"O","unit":"count"}}"#))
            .collect();
        format!("[{}]", all.join(","))
    }

    fn numbers(count: usize) -> Result<usize, BadAnswer> {
        let all: Vec<String> = (0..count)
            .map(|n| format!(r#"{{"output":"o{n}","date":"2026-11-23","value":"1"}}"#))
            .collect();
        let raw = format!(
            r#"{{"parts":[],"measures":[],"numbers":[{}]}}"#,
            all.join(",")
        );
        read_answer(raw.as_bytes(), &[]).map(|answer| answer.numbers.len())
    }

    #[test]
    fn an_output_is_declared_in_a_kpis_unit() {
        let money = r#"[{"id":"spent","label":"Spent","unit":"money","currency":"USD"}]"#;
        let read = described(money).unwrap();
        assert!(matches!(&read[0].unit, KpiUnit::Money { currency } if currency.as_str() == "USD"));
        assert!(described(r#"[{"id":"a","label":"A","unit":"meters"}]"#).is_err());
    }

    #[test]
    fn outputs_are_at_most_twenty_each_once_with_a_label() {
        assert_eq!(described(&outputs(MAX_OUTPUTS)).unwrap().len(), MAX_OUTPUTS);
        let past = [
            outputs(MAX_OUTPUTS + 1),
            r#"[{"id":"a","label":"","unit":"count"}]"#.to_owned(),
            format!(
                r#"[{{"id":"a","label":"{}","unit":"count"}}]"#,
                "x".repeat(MAX_LABEL + 1)
            ),
            r#"[{"id":"a","label":"A","unit":"count"},{"id":"a","label":"B","unit":"count"}]"#
                .to_owned(),
        ];
        for outputs in past {
            assert!(
                matches!(described(&outputs), Err(BadAnswer::OverLimit(_))),
                "{outputs}"
            );
        }
    }

    #[test]
    fn an_answer_holds_at_most_a_thousand_numbers() {
        assert_eq!(numbers(MAX_NUMBERS), Ok(MAX_NUMBERS));
        assert!(matches!(
            numbers(MAX_NUMBERS + 1),
            Err(BadAnswer::OverLimit(_))
        ));
    }
}
