//! The tickets the live sessions of the org's other teams work on, handed to a team's runtime with its `view` (docs/protocol.md,
//! "Tickets worked on elsewhere"). A team's harness leaves out of some findings an item that a running session of any team works
//! on, and it knows only the sessions on its own machine. The node holds the views of the org's teams, where each live agent lists
//! what it holds, so it tells the runtime which tickets those are, whose, and as of when. Nothing is sent to anyone.
use crate::config::HostedTeam;
use crate::node::Node;
use crate::team_needs::seen;
use agency_proto::elsewhere::{held_in, HandedElsewhere, TicketElsewhere, MOST_ELSEWHERE};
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

/// The tickets the live agents of the org's other teams hold, by team in the definition's order, as `gathered` shares them. A team
/// whose view cannot be read is left out: it is never said to work on nothing for lack of a read, and nothing of it is handed.
async fn elsewhere_of(
    node: &Node,
    definition: &OrgDefinition,
    hosted: &HostedTeam,
) -> HandedElsewhere {
    let teams = other_teams(definition, &hosted.team);
    let reads = teams.iter().map(|team| async move {
        let (view, as_of) = seen(node, &hosted.org, team).await?;
        // A view is kept under the team it was read for, and one that names another team is not taken as that team's word.
        (&view.team == team).then(|| held_in(&view, &as_of))
    });
    gathered(join_all(reads).await)
}

/// What each team's view gave, in the teams' order, as one list of at most `MOST_ELSEWHERE`: the first entries of each team, as
/// many as its share (`shares`), and the count of those left out.
fn gathered(per_team: Vec<Option<Vec<TicketElsewhere>>>) -> HandedElsewhere {
    let read: Vec<Vec<TicketElsewhere>> = per_team.into_iter().flatten().collect();
    let sizes: Vec<usize> = read.iter().map(Vec::len).collect();
    let held: usize = sizes.iter().sum();
    let tickets: Vec<TicketElsewhere> = read
        .into_iter()
        .zip(shares(&sizes, MOST_ELSEWHERE))
        .flat_map(|(team, share)| team.into_iter().take(share))
        .collect();
    let left_out = u32::try_from(held - tickets.len()).unwrap_or(u32::MAX);
    HandedElsewhere { tickets, left_out }
}

/// How many entries of each team fit in `most`: an equal share for each, and what a team with fewer leaves goes to those with
/// more. The teams are given from the one with the fewest, so that each next share is of what is still left.
fn shares(sizes: &[usize], most: usize) -> Vec<usize> {
    let mut fewest_first: Vec<usize> = (0..sizes.len()).collect();
    fewest_first.sort_by_key(|&team| sizes[team]);
    let mut given = vec![0; sizes.len()];
    let mut left = most;
    for (done, &team) in fewest_first.iter().enumerate() {
        given[team] = sizes[team].min(left / (sizes.len() - done));
        left -= given[team];
    }
    given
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
    use proptest::prelude::*;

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
        let tickets: Vec<&str> = found
            .tickets
            .iter()
            .map(|one| one.ticket.as_str())
            .collect();
        assert_eq!(tickets, vec!["web#1", "web#2", "lab#1"]);
        assert_eq!(found.left_out, 0);
    }

    #[test]
    fn a_team_that_holds_the_limit_leaves_the_others_theirs() {
        let found = gathered(vec![
            Some(held("web", MOST_ELSEWHERE)),
            Some(held("lab", 3)),
        ]);
        let expected: Vec<TicketElsewhere> = held("web", MOST_ELSEWHERE - 3)
            .into_iter()
            .chain(held("lab", 3))
            .collect();
        assert_eq!(found.tickets, expected);
        assert_eq!(found.left_out, 3);
    }

    #[test]
    fn teams_that_all_hold_more_than_their_share_are_cut_alike() {
        assert_eq!(shares(&[500, 500, 500], 500), vec![166, 167, 167]);
        assert_eq!(shares(&[900, 10, 900], 500), vec![245, 10, 245]);
    }

    proptest! {
        /// The sharing (agency#5281): the room is filled while there is something to fill it with, no team is given more than it
        /// holds, and a team that is cut is given as many as any other, within the one a division leaves over.
        #[test]
        fn the_limit_is_shared_among_the_teams(sizes in prop::collection::vec(0usize..900, 0..8)) {
            let given = shares(&sizes, MOST_ELSEWHERE);
            let held: usize = sizes.iter().sum();
            prop_assert_eq!(given.iter().sum::<usize>(), held.min(MOST_ELSEWHERE));
            for (&got, &size) in given.iter().zip(&sizes) {
                prop_assert!(got <= size);
                if got < size {
                    prop_assert!(given.iter().all(|&other| other <= got + 1), "{:?} of {:?}", given, sizes);
                }
            }
        }
    }
}
