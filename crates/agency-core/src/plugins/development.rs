//! The numbers of the teams of a unit, for the plugin "development numbers" ("Development numbers" of "The plugins
//! built into the node" in docs/protocol.md). They are the node's own evaluation of each team that runs here, worked out
//! by the same pieces `evaluation` uses (the delivery cache, the team's token usage) and asked in the same way, so that
//! a read of the plugin adds no call to the delivery service that a read of the evaluation would not make.
use crate::delivery::{development_numbers, of_team, Input, Period, WINDOW_DAYS};
use crate::evaluation::known_daily_costs;
use crate::node::Node;
use crate::ports::{NotRead, TeamNumbers, TeamReading, UnitUnknown};
use agency_proto::org::OrgDefinition;
use agency_proto::org_model::Unit;
use agency_proto::usage::DEFAULT_USAGE_DAYS;
use agency_proto::Id;
use std::time::Duration;

/// How long a read waits for the delivery numbers of a team: a call of a built-in plugin is cancelled at 20 seconds.
pub const FACTS_WAIT: Duration = Duration::from_secs(10);

/// The units of `definition` that hold a team and are `unit` or below it, in the definition's order; none of them when
/// the definition does not name `unit`.
fn teams_in(definition: &OrgDefinition, unit: &Id) -> Result<Vec<Unit>, UnitUnknown> {
    let units: Vec<Unit> = definition.units().collect();
    if !units.iter().any(|one| &one.id == unit) {
        return Err(UnitUnknown);
    }
    Ok(units
        .iter()
        .filter(|one| one.team.is_some() && is_at_or_below(&units, &one.id, unit))
        .cloned()
        .collect())
}

/// Whether `unit` is `of` or is in a unit below it. A chain of parents is never longer than the units, so a
/// definition with a loop ends.
fn is_at_or_below(units: &[Unit], unit: &Id, of: &Id) -> bool {
    let mut current = Some(unit);
    for _ in 0..=units.len() {
        let Some(id) = current else { return false };
        if id == of {
            return true;
        }
        current = units
            .iter()
            .find(|one| &one.id == id)
            .and_then(|one| one.parent.as_ref());
    }
    false
}

/// The numbers of each team of `unit` of `org`: its own team and those of the units below it, read together.
pub async fn numbers_of(node: &Node, org: &Id, unit: &Id) -> Result<Vec<TeamNumbers>, UnitUnknown> {
    let definition = node
        .store()
        .load_org_shared(org)
        .ok()
        .flatten()
        .map(|current| current.body.clone())
        .filter(OrgDefinition::is_in_units)
        .ok_or(UnitUnknown)?;
    let teams = teams_in(&definition, unit)?;
    let reads = teams.iter().map(|team| async move {
        TeamNumbers {
            team: team.id.clone(),
            label: team.label.clone(),
            reading: read_team(node, org, &team.id).await,
        }
    });
    Ok(futures_util::future::join_all(reads).await)
}

async fn read_team(node: &Node, org: &Id, team: &Id) -> TeamReading {
    let Some(hosted) = node.hosted(org, team) else {
        return TeamReading::OnAnotherNode;
    };
    let Some(source) = hosted.delivery_source() else {
        return TeamReading::NotRead(NotRead::NoRepositories);
    };
    let now = node.now();
    let offset = node.utc_offset();
    // The facts are asked from the start of the evaluation's own default period, which holds the 7 days: what the
    // delivery cache keeps for it serves the evaluation too, so that a read of this plugin never makes the evaluation
    // read the service again, or the other way round.
    let kept_since = Period::new(now, offset, DEFAULT_USAGE_DAYS.max(WINDOW_DAYS)).start();
    let Ok(facts) = node
        .delivery()
        .facts_within(&source, kept_since, FACTS_WAIT)
        .await
    else {
        return TeamReading::NotRead(NotRead::NotAvailable);
    };
    let pull_requests = of_team(hosted.delivery.as_ref(), facts.pull_requests);
    let costs = known_daily_costs(node, &hosted, WINDOW_DAYS).await;
    let input = Input {
        now,
        offset,
        days: WINDOW_DAYS,
        pull_requests: &pull_requests,
        runs: &facts.runs,
        cost_by_day: costs.as_deref().unwrap_or(&[]),
    };
    TeamReading::Read(development_numbers(&input, costs.is_some()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::keys::AccountKey;
    use agency_proto::org::Root;
    use agency_proto::org_units::OrgUnit;

    fn id(raw: &str) -> Id {
        Id::parse(raw).unwrap()
    }

    /// product > dev > app (a team) > ios (a team), product > web (a team), and ops (no team) apart.
    fn org() -> OrgDefinition {
        let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
        let departments = OrgDefinition::new(
            id("acme"),
            "Acme".into(),
            root,
            "2026-12-01T00:00:00Z".into(),
        );
        agency_proto::org_units::lift(&departments)
            .unwrap()
            .with_units(vec![
                OrgUnit::new(id("product"), "Product"),
                OrgUnit::new(id("dev"), "Dev").with_parent(Some(id("product"))),
                OrgUnit::new(id("app"), "App")
                    .with_parent(Some(id("dev")))
                    .with_team("https://one.example.com"),
                OrgUnit::new(id("ios"), "iOS")
                    .with_parent(Some(id("app")))
                    .with_team("https://two.example.com"),
                OrgUnit::new(id("web"), "Web")
                    .with_parent(Some(id("product")))
                    .with_team("https://one.example.com"),
                OrgUnit::new(id("ops"), "Ops"),
            ])
    }

    fn teams(unit: &str) -> Result<Vec<String>, UnitUnknown> {
        teams_in(&org(), &id(unit))
            .map(|found| found.iter().map(|one| one.id.to_string()).collect())
    }

    #[test]
    fn a_unit_has_its_own_team_and_the_teams_below_it_in_the_definitions_order() {
        assert_eq!(teams("product").unwrap(), ["app", "ios", "web"]);
        assert_eq!(teams("dev").unwrap(), ["app", "ios"]);
        assert_eq!(teams("app").unwrap(), ["app", "ios"]);
        assert_eq!(teams("ios").unwrap(), ["ios"]);
    }

    #[test]
    fn a_unit_with_no_team_in_or_below_it_has_none_and_is_not_unknown() {
        assert_eq!(teams("ops").unwrap(), Vec::<String>::new());
    }

    #[test]
    fn a_read_waits_for_the_delivery_numbers_inside_the_20_seconds_of_a_call() {
        assert_eq!(FACTS_WAIT, Duration::from_secs(10));
    }

    #[test]
    fn a_unit_the_definition_does_not_name_is_unknown() {
        assert_eq!(teams("nowhere"), Err(UnitUnknown));
    }

    #[test]
    fn a_chain_of_parents_that_loops_ends() {
        let units = vec![
            OrgUnit::new(id("a"), "A").with_parent(Some(id("b"))),
            OrgUnit::new(id("b"), "B").with_parent(Some(id("a"))),
        ];
        let units: Vec<Unit> = org().with_units(units).units().collect();
        assert!(!is_at_or_below(&units, &id("a"), &id("c")));
        assert!(is_at_or_below(&units, &id("a"), &id("b")));
    }
}
