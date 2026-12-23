//! The day numbers of the team a unit itself holds, for the plugin "delivery numbers" ("Delivery numbers" of "The
//! plugins built into the node" in docs/protocol.md). They are those of `outcomes.connectors`: the same days, cut by the
//! same rules, from the same delivery cache.
use super::development::FACTS_WAIT;
use crate::config::{DeliverySite, HostedTeam};
use crate::connectors::{day_numbers_of, facts_of, Facts, DAYS_BACK, MARGIN_DAYS};
use crate::delivery::{DayNumbers, Period};
use crate::node::Node;
use crate::ports::{DeliveryDays, Issues, NotRead, TeamDays, UnitUnknown, OLD_ISSUE_DAYS};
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
pub(super) fn holds_a_team(node: &Node, org: &Id, unit: &Id) -> Result<bool, UnitUnknown> {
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

/// The facts of the team's last days: those kept today, else what the source answers now; `None` when it cannot
/// be read.
async fn facts_for(
    node: &Node,
    kept: &KeptFacts,
    team: (Id, Id),
    today: &Date,
    site: &DeliverySite,
) -> Option<Facts> {
    if let Some(facts) = kept.of(&team, today, site) {
        return Some(facts);
    }
    let facts = facts_of(node, site, DAYS_READ, FACTS_WAIT).await.ok()?;
    if facts.saw_every_day_before(today) {
        kept.keep(team, today.clone(), site.clone(), facts.clone());
    }
    Some(facts)
}

/// The open issues of `site` now. A team that shares its repositories is not counted: its issues cannot be told.
async fn issues_of(node: &Node, hosted: &HostedTeam, site: &DeliverySite) -> Issues {
    let delivery = hosted.delivery.as_ref();
    if delivery.is_some_and(|delivery| delivery.team_field.is_some()) {
        return Issues::Shared;
    }
    // The start of the day that many days before today: the same all day, so that the cache serves it.
    let old = Period::new(node.now(), node.utc_offset(), OLD_ISSUE_DAYS + 1).start();
    node.delivery()
        .open_issues_within(site, old, FACTS_WAIT)
        .await
        .map_or(Issues::NotRead, Issues::Counted)
}

/// What is known of the team `unit` of `org` holds itself: never of a unit below it, and never of another node.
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
    // Together, so that the two waits for the source end inside the time a plugin's call has.
    let (facts, issues) = futures_util::future::join(
        facts_for(node, kept, team, &today, &site),
        issues_of(node, &hosted, &site),
    )
    .await;
    let Some(facts) = facts else {
        return Ok(DeliveryDays::NotRead(NotRead::NotAvailable));
    };
    let read_on = facts.read_on.clone();
    let numbers = day_numbers_of(node, &hosted, DAYS_READ, facts)
        .await
        .numbers;
    Ok(DeliveryDays::Read(TeamDays {
        days: finished(numbers, &today, read_on.as_ref()),
        today,
        issues,
    }))
}

#[cfg(test)]
mod tests;
