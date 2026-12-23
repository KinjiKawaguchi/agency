//! The tickets the live sessions of the org's other teams work on, handed to a team's runtime with its `view` (docs/protocol.md,
//! "Tickets worked on elsewhere"). A team's harness leaves out of some findings an item that a running session of any team works
//! on, and it knows only the sessions on its own machine. The node holds the views of the org's teams, where each live agent lists
//! what it holds, so it tells the runtime which tickets those are, whose, and as of when. Nothing is sent to anyone.
use crate::config::HostedTeam;
use crate::node::Node;
use crate::team_needs::seen;
use agency_proto::elsewhere::{held_in, TicketElsewhere, MOST_ELSEWHERE};
use agency_proto::{Id, OrgDefinition};
use futures_util::future::join_all;

/// The org's teams other than `team`, in the definition's order.
fn other_teams(definition: &OrgDefinition, team: &Id) -> Vec<Id> {
    definition
        .units()
        .filter(|unit| unit.team.is_some() && &unit.id != team)
        .map(|unit| unit.id)
        .collect()
}

/// The tickets the live agents of the org's other teams hold, by team in the definition's order, at most `MOST_ELSEWHERE`. A team
/// whose view cannot be read is left out: it is never said to work on nothing for lack of a read, and nothing of it is handed.
async fn elsewhere_of(
    node: &Node,
    definition: &OrgDefinition,
    hosted: &HostedTeam,
) -> Vec<TicketElsewhere> {
    let teams = other_teams(definition, &hosted.team);
    let reads = teams.iter().map(|team| async move {
        let (view, as_of) = seen(node, &hosted.org, team).await?;
        // A view is kept under the team it was read for, and one that names another team is not taken as that team's word.
        (&view.team == team).then(|| held_in(&view, &as_of))
    });
    gathered(join_all(reads).await)
}

/// What each team's view gave, in the teams' order, as one list of at most `MOST_ELSEWHERE`.
fn gathered(per_team: Vec<Option<Vec<TicketElsewhere>>>) -> Vec<TicketElsewhere> {
    per_team
        .into_iter()
        .flatten()
        .flatten()
        .take(MOST_ELSEWHERE)
        .collect()
}

/// Offers the team's runtime the tickets worked on elsewhere, before its next `view`. What is offered replaces what was offered
/// before, so a session that ended is no longer said to work on its ticket.
pub(crate) async fn offer(node: &Node, definition: &OrgDefinition, hosted: &HostedTeam) {
    if !node.runtime().takes_tickets_elsewhere(hosted).await {
        return;
    }
    let elsewhere = elsewhere_of(node, definition, hosted).await;
    node.runtime().offer_tickets_elsewhere(hosted, elsewhere);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(team: &str, count: usize) -> Vec<TicketElsewhere> {
        (1..=count)
            .map(|number| TicketElsewhere {
                team: Id::parse(team).unwrap(),
                ticket: format!("{team}#{number}"),
                as_of: "2026-12-22T09:00:00Z".to_owned(),
            })
            .collect()
    }

    #[test]
    fn the_teams_are_kept_in_order_and_a_team_not_read_adds_nothing() {
        let found = gathered(vec![Some(held("web", 2)), None, Some(held("lab", 1))]);
        let tickets: Vec<&str> = found.iter().map(|one| one.ticket.as_str()).collect();
        assert_eq!(tickets, vec!["web#1", "web#2", "lab#1"]);
    }

    #[test]
    fn at_most_the_limit_is_handed() {
        let found = gathered(vec![
            Some(held("web", MOST_ELSEWHERE)),
            Some(held("lab", 3)),
        ]);
        assert_eq!(found.len(), MOST_ELSEWHERE);
        assert!(found.iter().all(|one| one.team.as_str() == "web"));
    }
}
