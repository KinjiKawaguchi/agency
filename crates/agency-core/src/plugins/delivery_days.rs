//! The day numbers of the team a unit itself holds, for the plugin "delivery numbers" ("Delivery numbers" of "The
//! plugins built into the node" in docs/protocol.md). They are those of `outcomes.connectors`: the same days, cut by the
//! same rules, from the same delivery cache.
use super::development::FACTS_WAIT;
use crate::config::DeliverySite;
use crate::connectors::{day_numbers_of, facts_of, Facts, DAYS_BACK, MARGIN_DAYS};
use crate::delivery::{DayNumbers, Period};
use crate::node::Node;
use crate::ports::{DeliveryDays, NotRead, UnitUnknown};
use agency_proto::org::OrgDefinition;
use agency_proto::{Date, Id};
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

/// The days a read asks for: the finished days, the margin day before them, and today.
const DAYS_READ: u32 = DAYS_BACK + MARGIN_DAYS + 1;

/// Facts that saw every day before the day they are kept under: nothing a later read of that day says is entered,
/// so the delivery source is not asked again until the day changes.
#[derive(Default)]
pub struct KeptFacts(Mutex<HashMap<(Id, Id), Kept>>);

struct Kept {
    day: Date,
    site: DeliverySite,
    facts: Facts,
}

impl KeptFacts {
    fn of(&self, team: &(Id, Id), day: &Date, site: &DeliverySite) -> Option<Facts> {
        let kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.get(team)
            .filter(|one| &one.day == day && &one.site == site)
            .map(|one| one.facts.clone())
    }

    fn keep(&self, team: (Id, Id), day: Date, site: DeliverySite, facts: Facts) {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.insert(team, Kept { day, site, facts });
    }
}

/// Whether `unit` of `org` holds a team.
fn holds_a_team(node: &Node, org: &Id, unit: &Id) -> Result<bool, UnitUnknown> {
    let definition = node
        .store()
        .load_org_shared(org)
        .ok()
        .flatten()
        .map(|current| current.body.clone())
        .filter(OrgDefinition::is_in_units)
        .ok_or(UnitUnknown)?;
    let found = definition.units().find(|one| &one.id == unit);
    found.map(|one| one.team.is_some()).ok_or(UnitUnknown)
}

/// The days a number may be given for: not the oldest day read, and none that was not over, today included, when
/// the source was read (`read_on`).
fn finished(numbers: Vec<DayNumbers>, today: &Date, read_on: Option<&Date>) -> Vec<DayNumbers> {
    let end = read_on
        .filter(|read_on| read_on.as_str() < today.as_str())
        .unwrap_or(today);
    numbers
        .into_iter()
        .skip(MARGIN_DAYS as usize)
        .filter(|day| day.date.as_str() < end.as_str())
        .collect()
}

/// The days of the team `unit` of `org` holds itself: never of a unit below it, and never of another node.
pub async fn days_of(
    node: &Node,
    kept: &KeptFacts,
    org: &Id,
    unit: &Id,
) -> Result<DeliveryDays, UnitUnknown> {
    if !holds_a_team(node, org, unit)? {
        return Ok(DeliveryDays::NoTeam);
    }
    let Some(hosted) = node.hosted(org, unit) else {
        return Ok(DeliveryDays::OnAnotherNode);
    };
    let Some(site) = hosted.delivery_source() else {
        return Ok(DeliveryDays::NotRead(NotRead::NoRepositories));
    };
    let today = Period::new(node.now(), node.utc_offset(), 1).last();
    let team = (org.clone(), unit.clone());
    let facts = match kept.of(&team, &today, &site) {
        Some(facts) => facts,
        None => {
            let Ok(facts) = facts_of(node, &site, DAYS_READ, FACTS_WAIT).await else {
                return Ok(DeliveryDays::NotRead(NotRead::NotAvailable));
            };
            if facts.saw_every_day_before(&today) {
                kept.keep(team, today.clone(), site, facts.clone());
            }
            facts
        }
    };
    let read_on = facts.read_on.clone();
    let numbers = day_numbers_of(node, &hosted, DAYS_READ, facts)
        .await
        .numbers;
    Ok(DeliveryDays::Read(finished(
        numbers,
        &today,
        read_on.as_ref(),
    )))
}

#[cfg(test)]
mod tests;
