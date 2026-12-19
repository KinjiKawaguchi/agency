//! `move_ticket` (agency#4632): the agent that heads a team's unit moves a ticket of the team's board to another status
//! through `agency mcp`. The node checks, before the runtime is run, that the agent is a participant of the team as any
//! agent's tool does, that the org's signed definition names that agent as the head of the team's unit, and that the
//! runtime gives the ticket a `moveWith`; it then hands the move to the runtime's optional op `moveTicket`.
use super::{agent_of, refused, By};
use crate::config::HostedTeam;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use agency_proto::agent_tools::AgentMoveTicket;
use agency_proto::{Id, OrgDefinition};

/// `name` moves the ticket `moved.ticket` of team `team` to `moved.status`. An agent that does not head the team's
/// unit is refused (403), and so is a ticket the runtime gives no `moveWith` (409), before the runtime is asked to move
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
    if !heads_team(&definition, team, agent.as_ref()) {
        return Err(Error::new(
            ErrorKind::Forbidden,
            format!("{name} does not head the unit of team {org}/{team}, so it moves none of its tickets"),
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

/// Whether `definition` names `agent` as the head of the unit `team`. An org not written in units, a team with no
/// unit, a unit with no head, and a participant with no id of the org head nothing.
pub(crate) fn heads_team(definition: &OrgDefinition, team: &Id, agent: Option<&Id>) -> bool {
    let Some(agent) = agent else {
        return false;
    };
    definition.is_in_units()
        && definition
            .units()
            .any(|unit| &unit.id == team && unit.head.as_ref() == Some(agent))
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::org::Root;
    use agency_proto::org_units::{lift, Agent, OrgUnit};
    use agency_proto::AccountKey;

    fn id(raw: &str) -> Id {
        Id::parse(raw).unwrap()
    }

    /// Acme in units, each unit `(id, head)`, with the agent `lead`.
    fn org(units: &[(&str, Option<&str>)]) -> OrgDefinition {
        let key = AccountKey::from_seed([1; 32]).public();
        let units = units
            .iter()
            .map(|(unit, head)| OrgUnit::new(id(unit), *unit).with_head(head.map(id)))
            .collect();
        let flat = OrgDefinition::new(
            id("acme"),
            "Acme".into(),
            Root::new(id("alice"), key),
            "2026-12-01T00:00:00Z".into(),
        );
        lift(&flat)
            .unwrap()
            .with_agents(vec![Agent::new(id("lead"), "Lead", Some(id("app")))])
            .with_units(units)
    }

    #[test]
    fn only_the_head_of_the_teams_unit_heads_the_team() {
        let definition = org(&[
            ("top", Some("lead")),
            ("app", Some("lead")),
            ("web", Some("alice")),
        ]);
        assert!(definition.is_in_units());
        assert!(heads_team(&definition, &id("app"), Some(&id("lead"))));
        assert!(
            !heads_team(&definition, &id("web"), Some(&id("lead"))),
            "another's unit"
        );
        assert!(
            !heads_team(&definition, &id("app"), Some(&id("alice"))),
            "not its head"
        );
        assert!(
            !heads_team(&definition, &id("qa"), Some(&id("lead"))),
            "no such unit"
        );
        assert!(
            !heads_team(&definition, &id("app"), None),
            "no id of the org"
        );
    }

    #[test]
    fn a_unit_with_no_head_is_headed_by_no_one() {
        let definition = org(&[("app", None)]);
        assert!(!heads_team(&definition, &id("app"), Some(&id("lead"))));
    }
}
