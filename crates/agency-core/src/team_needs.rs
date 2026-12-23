//! The teams below a team that need members, handed to the team's runtime with its `view` (docs/protocol.md, "Teams that
//! need members"). The lead of a unit cannot read the view of a team below it, and what a team's runtime says in its own
//! `view` (`needsMembers`) would reach the lead of the unit above only if someone pushed it. So the node, which holds the
//! views of the teams below, tells the runtime of the team above what they say: how many issues wait, since when, and when
//! the node got that view. Nothing is sent to anyone, and no issue is named.
use crate::config::HostedTeam;
use crate::node::Node;
use agency_proto::needs::{NeedsBelow, NeedsMembers, MOST_NEEDING};
use agency_proto::unit_keys::subtree;
use agency_proto::{Id, OrgDefinition, TeamView};
use futures_util::future::{join_all, select, Either};
use std::time::Duration;

/// How long the view of a team below is waited for; a team that does not answer in time is left out.
const WAIT: Duration = Duration::from_secs(2);

/// A team below the team, with the name the definition gives it.
struct Below {
    team: Id,
    label: String,
}

/// The teams in the unit below the team's own, in the definition's order.
fn teams_below(definition: &OrgDefinition, team: &Id) -> Vec<Below> {
    let tree = subtree(definition, team);
    definition
        .units()
        .filter(|unit| &unit.id != team && tree.contains(&unit.id) && unit.team.is_some())
        .map(|unit| Below {
            team: unit.id,
            label: unit.label,
        })
        .collect()
}

/// What a view says it needs, as of `as_of`; none when it says nothing.
fn needing(below: &Below, needs: Option<&NeedsMembers>, as_of: String) -> Option<NeedsBelow> {
    NeedsBelow::of(below.team.clone(), below.label.clone(), needs?, as_of)
}

/// The view of a team of the org as this node has it, and when it got it: the runtime's view for a team it hosts (kept for up to a
/// minute by the runtime adapter, so `asOf` is the time of the read to within that), the last copy it kept of a team on another
/// node. `None` when the view cannot be read: a team is never said to need nothing for lack of a read.
pub(crate) async fn seen(node: &Node, org: &Id, team: &Id) -> Option<(TeamView, String)> {
    match node.hosted(org, team) {
        Some(hosted) => {
            let read = Box::pin(node.runtime().view(&hosted));
            match select(read, node.sleep(WAIT)).await {
                Either::Left((Ok(view), _)) => Some((view, node.now_text())),
                _ => None,
            }
        }
        None => {
            let replica = node.store().load_replica(org, team).ok()??;
            Some((replica.view?, replica.fetched_at?))
        }
    }
}

/// The teams below `hosted` that say they need members, the longest-waiting first.
async fn below_of(node: &Node, definition: &OrgDefinition, hosted: &HostedTeam) -> Vec<NeedsBelow> {
    let teams = teams_below(definition, &hosted.team);
    let reads = teams.iter().map(|below| async move {
        let (view, as_of) = seen(node, &hosted.org, &below.team).await?;
        needing(below, view.needs_members.as_ref(), as_of)
    });
    let mut found: Vec<NeedsBelow> = join_all(reads).await.into_iter().flatten().collect();
    found.sort_by(|a, b| {
        a.since
            .as_str()
            .cmp(b.since.as_str())
            .then_with(|| a.team.as_str().cmp(b.team.as_str()))
    });
    found.truncate(MOST_NEEDING);
    found
}

/// Offers the team's runtime what the teams below it say they need, before its next `view`. What is offered replaces what was
/// offered before, so a team that no longer needs members is not said to.
pub(crate) async fn offer(node: &Node, definition: &OrgDefinition, hosted: &HostedTeam) {
    if !node.runtime().takes_needs_below(hosted).await {
        return;
    }
    let below = below_of(node, definition, hosted).await;
    node.runtime().offer_needs_below(hosted, below);
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::needs::NeedingIssue;
    use agency_proto::Timestamp;

    fn below(team: &str) -> Below {
        Below {
            team: Id::parse(team).unwrap(),
            label: format!("Team {team}"),
        }
    }

    fn needs(waited: &[u32]) -> NeedsMembers {
        NeedsMembers {
            since: Timestamp::parse("2026-12-19T08:00:00Z").unwrap(),
            issues: waited
                .iter()
                .map(|hours| NeedingIssue {
                    reference: "app#1".to_owned(),
                    priority: None,
                    waited_hours: *hours,
                })
                .collect(),
        }
    }

    #[test]
    fn a_team_below_that_says_it_needs_members_is_handed_up_with_the_time_of_its_view() {
        let one = needing(
            &below("web"),
            Some(&needs(&[26, 40])),
            "2026-12-20T09:00:00Z".to_owned(),
        )
        .unwrap();
        assert_eq!(one.label, "Team web");
        assert_eq!((one.count, one.longest_waited_hours), (2, 40));
        assert_eq!(one.as_of, "2026-12-20T09:00:00Z");
    }

    #[test]
    fn a_team_below_that_says_nothing_is_not_handed_up() {
        assert_eq!(needing(&below("web"), None, "x".to_owned()), None);
        assert_eq!(
            needing(&below("web"), Some(&needs(&[])), "x".to_owned()),
            None
        );
    }
}
