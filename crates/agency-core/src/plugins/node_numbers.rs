//! The numbers of the node as a whole, for the plugin "node numbers" ("Node numbers" of "The plugins built into the
//! node" in docs/protocol.md): the share of the weekly usage limit, from the readings the node's collector keeps of its
//! funding sources. Nothing of a unit is read; the unit of the attachment only says whether it is a top one.
use crate::delivery::{proto_date, Period};
use crate::node::Node;
use crate::ports::{LimitDay, ReleaseArrivals, UnitUnknown, UsageReading, WeeklyLimit};
use crate::releases;
use agency_proto::clock::{self, UtcOffset};
use agency_proto::org::OrgDefinition;
use agency_proto::{Date, Id};
use std::collections::BTreeMap;

/// Whether `unit` of `org` has no unit above it.
fn is_top(node: &Node, org: &Id, unit: &Id) -> Result<bool, UnitUnknown> {
    let definition = node
        .store()
        .load_org_shared(org)
        .ok()
        .flatten()
        .map(|current| current.body.clone())
        .filter(OrgDefinition::is_in_units)
        .ok_or(UnitUnknown)?;
    let found = definition.units().find(|one| &one.id == unit);
    found.map(|one| one.parent.is_none()).ok_or(UnitUnknown)
}

/// Each finished day's share: of the last reading each source took that day, the highest. `sources` holds each
/// source's readings, oldest first.
fn highest_by_day(sources: &[Vec<UsageReading>], offset: UtcOffset, today: &Date) -> Vec<LimitDay> {
    let day_of = |reading: &UsageReading| {
        let at = clock::parse(reading.at.as_str())?;
        Some(proto_date(at.to_offset(offset).date()))
    };
    let mut highest: BTreeMap<String, LimitDay> = BTreeMap::new();
    for readings in sources {
        // Oldest first, so that what is kept of a day is its last reading.
        let last: BTreeMap<String, (Date, u32)> = readings
            .iter()
            .filter_map(|reading| {
                let date = day_of(reading)?;
                Some((date.as_str().to_owned(), (date, reading.seven_day)))
            })
            .collect();
        for (key, (date, percent)) in last {
            if date.as_str() >= today.as_str() {
                continue;
            }
            let day = highest.entry(key).or_insert(LimitDay { date, percent });
            day.percent = day.percent.max(percent);
        }
    }
    highest.into_values().collect()
}

/// The node's weekly limit by day, when `unit` is a top unit of `org`.
pub fn weekly_limit(node: &Node, org: &Id, unit: &Id) -> Result<WeeklyLimit, UnitUnknown> {
    if !is_top(node, org, unit)? {
        return Ok(WeeklyLimit::NotTheTopUnit);
    }
    let readings: Vec<Vec<UsageReading>> = node
        .config()
        .funding
        .iter()
        .map(|source| node.funding().readings(source))
        .collect();
    let today = Period::new(node.now(), node.utc_offset(), 1).last();
    Ok(WeeklyLimit::Read(highest_by_day(
        &readings,
        node.utc_offset(),
        &today,
    )))
}

/// How long releases took to reach the owner's nodes, when `unit` is a top unit of `org`.
pub async fn release_arrivals(
    node: &Node,
    org: &Id,
    unit: &Id,
) -> Result<ReleaseArrivals, UnitUnknown> {
    if !is_top(node, org, unit)? {
        return Ok(ReleaseArrivals::NotTheTopUnit);
    }
    let days = releases::release_arrivals(node, org).await;
    Ok(days.map_or(ReleaseArrivals::NotRead, ReleaseArrivals::Read))
}

#[cfg(test)]
mod tests;
