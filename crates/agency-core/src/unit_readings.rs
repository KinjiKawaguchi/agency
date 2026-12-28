//! Where the targets of a unit and of the units below it stand, by each unit's own numbers (docs/protocol.md, "A unit's
//! readings"). A number is a unit's own when a plugin attached to that unit gave it: a KPI no such plugin feeds has no
//! figure for the unit, however many numbers the org holds. Who may call it is decided by the Client API (owner only).
use crate::client::membership;
use crate::error::{Error, Result};
use crate::node::Node;
use crate::outcome_readings::{planned_aims, read_one, Planned};
use crate::outcomes::{calendar_day, effective};
use crate::plugins::{kpi_gaps, CountedFrom, Gap, KeptSource, KpiSources, LinkStarts};
use crate::ships::{aimed_views, remember};
use agency_proto::clock::CalendarDate;
use agency_proto::observation::{Observation, Source};
use agency_proto::reading::ReadingState;
use agency_proto::unit_keys::subtree;
use agency_proto::unit_reading::{
    FigureState, TargetReading, UnitReading, UnitReadings, UNIT_POINT_DAYS,
};
use agency_proto::{Id, OrgDefinition, Timestamp};
use std::collections::{HashMap, HashSet};

/// What the node has read, which every target is worked out from.
struct Kept<'a> {
    definition: &'a OrgDefinition,
    observations: Vec<Observation>,
    sources: KpiSources,
    starts: LinkStarts,
    gaps: HashMap<Id, Gap>,
    planned: Vec<Planned<'a>>,
    today: CalendarDate,
}

/// The numbers of the link's KPI that are the unit's: those of each day the link's plugin gave one, counted from `from`,
/// as they count now (a correction entered by hand on such a day wins, as in every reading), oldest first.
fn own_numbers(
    observations: &[Observation],
    link: &KeptSource,
    from: CountedFrom<'_>,
) -> Vec<Observation> {
    let is_counted = |entered_at: &Timestamp| match from {
        CountedFrom::All => true,
        CountedFrom::Since(start) => entered_at.as_str() >= start.as_str(),
        CountedFrom::Nothing => false,
    };
    let of_kpi = || observations.iter().filter(|one| one.kpi == link.kpi);
    let days: HashSet<&str> = of_kpi()
        .filter(
            |one| matches!(&one.source, Source::Connector { name } if name == link.plugin.as_str()),
        )
        .filter(|one| is_counted(&one.entered_at))
        .map(|one| one.date.as_str())
        .collect();
    let on_those_days = of_kpi().filter(|one| days.contains(one.date.as_str()));
    effective(on_those_days.cloned().collect())
        .into_values()
        .collect()
}

/// The numbers dated in the last `UNIT_POINT_DAYS` days, `today` the last of them.
fn recent(numbers: &[Observation], today: CalendarDate) -> Vec<Observation> {
    numbers
        .iter()
        .filter(|one| {
            calendar_day(&one.date).is_some_and(|day| (today - day).whole_days() < UNIT_POINT_DAYS)
        })
        .cloned()
        .collect()
}

fn target_reading(kept: &Kept<'_>, unit: &Id, kpi: &Id) -> TargetReading {
    let org = &kept.definition.org;
    let link = kept
        .sources
        .link_of(org, kpi)
        .filter(|link| &link.unit == unit);
    let numbers = link.map_or_else(Vec::new, |link| {
        own_numbers(&kept.observations, link, kept.starts.of_link(link))
    });
    let figure = match link {
        None => FigureState::NotLinked,
        Some(_) if numbers.is_empty() => FigureState::NoNumber,
        Some(_) => FigureState::Known,
    };
    let gap = link.and_then(|_| kept.gaps.get(kpi));
    let teams = subtree(kept.definition, unit);
    let work = kept
        .planned
        .iter()
        .enumerate()
        .filter(|(_, one)| teams.contains(&one.team) && &one.aim.kpi == kpi)
        .map(|(index, _)| read_one(&kept.planned, index, &numbers, kept.today))
        .filter(|reading| reading.state != ReadingState::NotShipped)
        .collect();
    TargetReading {
        kpi: kpi.clone(),
        figure,
        first: numbers.first().cloned(),
        latest: numbers.last().cloned(),
        points: recent(&numbers, kept.today),
        unread: gap == Some(&Gap::Unread),
        uncounted: match gap {
            Some(Gap::Uncounted(why)) => Some(*why),
            _ => None,
        },
        work,
    }
}

/// The unit and each unit below it that has a target, in the order of the definition.
fn units_read(kept: &Kept<'_>, unit: &Id) -> Vec<UnitReading> {
    let under = subtree(kept.definition, unit);
    kept.definition
        .units()
        .filter(|one| under.contains(&one.id))
        .filter(|one| !kept.definition.targets_of(&one.id).is_empty())
        .map(|one| UnitReading {
            targets: kept
                .definition
                .targets_of(&one.id)
                .iter()
                .map(|target| target_reading(kept, &one.id, &target.kpi))
                .collect(),
            unit: one.id.clone(),
        })
        .collect()
}

/// `GET /api/orgs/<org>/units/<unit>/readings`. As for the aims' readings, the node first writes down the ship days it
/// sees. A unit the definition does not name is not found.
pub async fn unit_readings(node: &Node, org: &Id, unit: &Id) -> Result<UnitReadings> {
    let (doc, _) = membership(node, org)?;
    let definition = &doc.body;
    if !definition.is_in_units() || !definition.units().any(|one| &one.id == unit) {
        return Err(Error::not_found(format!("no unit {unit} in org {org}")));
    }
    let views = aimed_views(node, definition).await?;
    let shipped = remember(node, definition, &views)?;
    let kept = Kept {
        definition,
        observations: node.store().observations(org)?,
        sources: node.store().kpi_sources()?,
        starts: node.store().kpi_link_starts()?,
        gaps: kpi_gaps(node, org, definition)?,
        planned: planned_aims(node, definition, &views, &shipped),
        today: node.now().to_offset(node.utc_offset()).date(),
    };
    let generated_at =
        Timestamp::parse(&node.now_text()).map_err(|error| Error::internal(error.to_string()))?;
    Ok(UnitReadings {
        org: org.clone(),
        generated_at,
        units: units_read(&kept, unit),
    })
}

#[cfg(test)]
mod tests;
