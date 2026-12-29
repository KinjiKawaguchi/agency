//! How long the requests of the team a unit itself holds waited for their answer, for the plugin "delivery numbers"
//! ("Delivery numbers" of "The plugins built into the node" in docs/protocol.md): from the record of the decisions
//! this node applied to the team, by the day each was applied.
use super::delivery_days::holds_a_team;
use crate::connectors::DAYS_BACK;
use crate::delivery::{proto_date, Period};
use crate::node::Node;
use crate::ports::{DayWait, UnitUnknown, Wait};
use agency_proto::applied_decisions::AppliedDecision;
use agency_proto::clock::{self, UtcOffset};
use agency_proto::evaluation::median;
use agency_proto::{Date, Id};
use std::collections::BTreeMap;

/// The seconds a line's request waited; none when the line does not say when it was asked, or says a time after the
/// one it was applied at.
fn seconds_waited(line: &AppliedDecision) -> Option<u64> {
    let asked = clock::parse(line.asked_at.as_deref()?)?;
    let applied = clock::parse(&line.applied_at)?;
    u64::try_from((applied - asked).whole_seconds()).ok()
}

/// Each day from `first` to the one before `today` that has a known wait, oldest first.
fn by_day(
    lines: &[AppliedDecision],
    offset: UtcOffset,
    first: &Date,
    today: &Date,
) -> Vec<DayWait> {
    let mut days: BTreeMap<String, (Date, Vec<u64>)> = BTreeMap::new();
    for line in lines {
        let Some(applied) = clock::parse(&line.applied_at) else {
            continue;
        };
        let date = proto_date(applied.to_offset(offset).date());
        if date.as_str() < first.as_str() || date.as_str() >= today.as_str() {
            continue;
        }
        if let Some(seconds) = seconds_waited(line) {
            let day = days.entry(date.as_str().to_owned());
            day.or_insert_with(|| (date, vec![])).1.push(seconds);
        }
    }
    days.into_values()
        .filter_map(|(date, waited)| {
            let wait = Wait {
                median_seconds: median(&waited)?,
                decisions: u32::try_from(waited.len()).ok()?,
            };
            Some(DayWait { date, wait })
        })
        .collect()
}

/// The waits of the last finished days of the team `unit` of `org` holds itself: never of a unit below it, and none
/// when the team does not run on this node.
pub fn waits_of(node: &Node, org: &Id, unit: &Id) -> Result<Vec<DayWait>, UnitUnknown> {
    if !holds_a_team(node, org, unit)? || node.hosted(org, unit).is_none() {
        return Ok(vec![]);
    }
    let lines =
        node.store()
            .applied_lines(org, unit, node.config().audit.keep_days, &node.now_text());
    let days = Period::new(node.now(), node.utc_offset(), DAYS_BACK + 1);
    let first = proto_date(days.start().to_offset(node.utc_offset()).date());
    let today = days.last();
    Ok(by_day(&lines, node.utc_offset(), &first, &today))
}

#[cfg(test)]
mod tests;
