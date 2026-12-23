//! Properties of which days a read brings ("A KPI's numbers from a plugin" in docs/protocol.md), over generated answers
//! and days:
//!
//! - **Only days before today**, and only of the linked output.
//! - **Every such day either answer has is brought, once.**
//! - **The later answer's number wins** on a day both have.
//!
//! What is assumed: an answer has at most one number for a day of an output, as `read_answer` holds it.
use super::finished_days;
use agency_proto::plugin::PluginNumber;
use agency_proto::target::TargetValue;
use agency_proto::{Date, Id};
use proptest::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

fn date(day: u8) -> Date {
    Date::parse(&format!("2026-11-{day:02}")).expect("a day of November")
}

/// An answer's numbers: for each of two outputs, at most one for each day, with any value.
fn numbers() -> impl Strategy<Value = Vec<PluginNumber>> {
    prop::collection::btree_map((0u8..2, 1u8..29), 0u32..1000, 0..20).prop_map(|made| {
        made.into_iter()
            .map(|((output, day), value)| PluginNumber {
                output: Id::parse(if output == 0 { "linked" } else { "other" }).expect("an id"),
                date: date(day),
                value: TargetValue::parse(&value.to_string()).expect("a value"),
            })
            .collect()
    })
}

fn by_day(numbers: &[PluginNumber], today: &Date) -> BTreeMap<String, TargetValue> {
    numbers
        .iter()
        .filter(|one| one.output.as_str() == "linked" && one.date.as_str() < today.as_str())
        .map(|one| (one.date.as_str().to_owned(), one.value.clone()))
        .collect()
}

proptest! {
    #[test]
    fn the_finished_days_of_both_answers_each_once_with_the_later_number(
        earlier in numbers(),
        latest in numbers(),
        today in 1u8..29,
    ) {
        let today = date(today);
        let linked = Id::parse("linked").expect("an id");
        let found = finished_days(&earlier, &latest, &linked, &today);
        let (before, after) = (by_day(&earlier, &today), by_day(&latest, &today));
        let days: BTreeSet<&str> = before.keys().chain(after.keys()).map(String::as_str).collect();
        prop_assert_eq!(found.keys().copied().collect::<BTreeSet<_>>(), days);
        for (day, number) in found {
            prop_assert_eq!(&number.output, &linked);
            let wanted = after.get(day).or_else(|| before.get(day));
            prop_assert_eq!(Some(&number.value), wanted);
        }
    }
}
