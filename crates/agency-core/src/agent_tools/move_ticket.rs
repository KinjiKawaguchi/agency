//! `move_ticket` (agency#4632): the agent the root delegated a team's unit to, or a unit above it, moves a ticket of the
//! team's board to another status through `agency mcp`. The node checks, before the runtime is run, that the agent is a
//! participant of the team as any agent's tool does, that the org's signed definition holds a delegation to that agent
//! of the team's unit or of a unit above it that has not ended, and that the runtime gives the ticket a `moveWith`; it
//! then hands the move to the runtime's optional op `moveTicket`. The authority is the one the root signed
//! (`root.agentDelegations`): who heads a unit decides nothing (agency#674).
use super::{agent_of, refused, By};
use crate::config::HostedTeam;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use agency_proto::agent_tools::AgentMoveTicket;
use agency_proto::agent_unit_keys::{delegation_of, AgentDelegation};
use agency_proto::clock::{self, OffsetDateTime};
use agency_proto::{Id, OrgDefinition};

/// `name` moves the ticket `moved.ticket` of team `team` to `moved.status`. An agent the root delegated neither the
/// team's unit nor a unit above it is refused (403), and so is a ticket the runtime gives no `moveWith` (409), before the runtime is asked to move
/// anything.
pub async fn move_ticket(
    node: &Node,
    org: &Id,
    team: &Id,
    name: &str,
    by: &By,
    moved: AgentMoveTicket,
) -> Result<()> {
    moved.check().map_err(Error::bad_request)?;
    let (hosted, _view) = agent_of(node, org, team, name, by).await?;
    let definition = node
        .store()
        .load_org(org)?
        .ok_or_else(|| Error::not_found(format!("this node holds no version of org {org}")))?
        .body;
    let agent = org_id_of(&hosted, name);
    if !is_delegated(&definition, team, agent.as_ref(), node.now()) {
        return Err(Error::new(
            ErrorKind::Forbidden,
            format!("the root delegated neither the unit of team {org}/{team} nor a unit above it to {name}, so it moves none of its tickets"),
        ));
    }
    let tickets = node.runtime().tickets(&hosted).await.map_err(refused)?;
    let ticket = tickets
        .all()
        .into_iter()
        .find(|one| one.reference == moved.ticket)
        .ok_or_else(|| {
            Error::not_found(format!("team {org}/{team} has no ticket {}", moved.ticket))
        })?;
    let target = ticket.move_with.clone().ok_or_else(|| {
        Error::new(
            ErrorKind::Conflict,
            format!("the team's runtime cannot move ticket {}", moved.ticket),
        )
    })?;
    node.runtime()
        .move_ticket(&hosted, name, &target, moved.status)
        .await
        .map_err(refused)
}

/// The org's id of the team's participant `name`: what the team's `people` maps it to, or the name itself when it is
/// an id, as a team's runtime reports an agent of the org.
fn org_id_of(hosted: &HostedTeam, name: &str) -> Option<Id> {
    hosted
        .people
        .get(name)
        .cloned()
        .or_else(|| Id::parse(name).ok())
}

/// Whether `definition` delegates `team`'s unit, or a unit above it, to `agent`, and that delegation and every one
/// above it are still before their end at `now`. An org not written in units, one whose recovery waits, a participant
/// with no id of the org, and a delegation to another agent give nothing.
pub(crate) fn is_delegated(
    definition: &OrgDefinition,
    team: &Id,
    agent: Option<&Id>,
    now: OffsetDateTime,
) -> bool {
    let Some(agent) = agent else {
        return false;
    };
    if !definition.is_in_units() || definition.root.pending.is_some() {
        return false;
    }
    let units: Vec<_> = definition.units().collect();
    let mut at = Some(team.clone());
    // A unit's chain is at most as long as the org has units, so a parent that loops ends the walk.
    for _ in 0..units.len() {
        let Some(unit) = at
            .as_ref()
            .and_then(|id| units.iter().find(|one| &one.id == id))
        else {
            return false;
        };
        let held = delegation_of(definition, &unit.id)
            .is_some_and(|one| &one.agent == agent && is_live(definition, one, now));
        if held {
            return true;
        }
        at = unit.parent.clone();
    }
    false
}

/// Whether `delegation` and every delegation above it (`under`) are before their end at `now`: a delegation is valid
/// only while every one above it is.
fn is_live(definition: &OrgDefinition, delegation: &AgentDelegation, now: OffsetDateTime) -> bool {
    let mut current = Some(delegation);
    let mut steps = 0;
    while let Some(one) = current {
        let ended = one
            .until
            .as_deref()
            .is_some_and(|until| clock::parse(until).is_none_or(|until| now > until));
        steps += 1;
        if ended || steps > definition.root.agent_delegations.len() {
            return false;
        }
        current = one
            .under
            .as_ref()
            .and_then(|above| delegation_of(definition, above));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::clock::Duration;
    use agency_proto::org::Root;
    use agency_proto::org_units::{lift, Agent, OrgUnit};
    use agency_proto::AccountKey;

    fn id(raw: &str) -> Id {
        Id::parse(raw).unwrap()
    }

    fn now() -> OffsetDateTime {
        clock::parse("2026-12-19T00:00:00Z").unwrap()
    }

    fn delegation(unit: &str, agent: &str, seed: u8) -> AgentDelegation {
        AgentDelegation::new(
            id(unit),
            id(agent),
            AccountKey::from_seed([seed; 32]).public(),
        )
    }

    /// Acme in units: `top`, `dev` below it, and the team `app` below `dev`, with these delegations.
    fn org(delegations: Vec<AgentDelegation>) -> OrgDefinition {
        let key = AccountKey::from_seed([1; 32]).public();
        let flat = OrgDefinition::new(
            id("acme"),
            "Acme".into(),
            Root::new(id("alice"), key),
            "2026-12-01T00:00:00Z".into(),
        );
        let units = vec![
            OrgUnit::new(id("top"), "Top"),
            OrgUnit::new(id("dev"), "Dev").with_parent(Some(id("top"))),
            OrgUnit::new(id("app"), "App").with_parent(Some(id("dev"))),
        ];
        let mut definition = lift(&flat)
            .unwrap()
            .with_agents(vec![
                Agent::new(id("lead"), "Lead", Some(id("app"))),
                Agent::new(id("helper"), "Helper", Some(id("app"))),
            ])
            .with_units(units);
        definition.root.agent_delegations = delegations;
        definition
    }

    fn may(definition: &OrgDefinition, agent: &str) -> bool {
        is_delegated(definition, &id("app"), Some(&id(agent)), now())
    }

    #[test]
    fn the_agent_the_teams_unit_or_a_unit_above_it_is_delegated_to_moves_its_tickets() {
        assert!(may(&org(vec![delegation("app", "lead", 2)]), "lead"));
        assert!(
            may(&org(vec![delegation("dev", "lead", 2)]), "lead"),
            "a unit above"
        );
        assert!(
            may(&org(vec![delegation("top", "lead", 2)]), "lead"),
            "the top"
        );
    }

    #[test]
    fn no_delegation_or_one_to_another_agent_gives_nothing() {
        assert!(!may(&org(vec![]), "lead"));
        assert!(!may(&org(vec![delegation("app", "helper", 2)]), "lead"));
        let elsewhere = org(vec![delegation("app", "lead", 2)]);
        assert!(
            !is_delegated(&elsewhere, &id("qa"), Some(&id("lead")), now()),
            "no such unit"
        );
        assert!(
            !is_delegated(&elsewhere, &id("app"), None, now()),
            "no id of the org"
        );
    }

    #[test]
    fn an_ended_delegation_or_one_under_an_ended_one_gives_nothing() {
        let ended = clock::format(now() - Duration::hours(1));
        let later = clock::format(now() + Duration::hours(1));
        let past = delegation("app", "lead", 2).with_until(Some(ended.clone()));
        assert!(!may(&org(vec![past]), "lead"));
        let running = delegation("app", "lead", 2).with_until(Some(later));
        assert!(may(&org(vec![running]), "lead"));
        let above = delegation("dev", "boss", 3).with_until(Some(ended));
        let below = delegation("app", "lead", 2).with_under(Some(id("dev")));
        assert!(
            !may(&org(vec![above, below]), "lead"),
            "valid only while the one above is"
        );
    }

    #[test]
    fn no_delegation_counts_while_a_recovery_waits() {
        let mut definition = org(vec![delegation("app", "lead", 2)]);
        definition.root.pending = Some(agency_proto::org::PendingRoot::default());
        assert!(!may(&definition, "lead"));
    }
}
