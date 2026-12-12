//! What the push pass reads of the agents' replies to this node's account (agency#824): the replies and held replies
//! kept for it, with no text, and an agent's label as a person reads it. Labels come from a runtime, so they pass
//! through `printable` before anything shows them (RED-67).
use super::RecordEntry;
use crate::node::Node;
use crate::views;
use agency_proto::org::printable;
use agency_proto::{clock, Id};

/// A reply, or a held reply, kept for this node's account: where it is and when, never its words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplyRead {
    pub org: Id,
    pub team: Id,
    /// The agent: its `talkWith`.
    pub talk_with: String,
    /// The reply's id, unique in its team's conversations.
    pub id: String,
    /// The time the reply carries (RFC 3339, UTC).
    pub at: String,
    /// Held back because it looked as if it held a secret: there is no text to show.
    pub is_held: bool,
}

/// Every reply kept for this node's account, in every team of every org it is a member of, oldest first. A team's
/// conversation that cannot be read is an error, never a shorter list: the push pass would take the replies it did not
/// see for ones that were not there.
pub fn replies_for(node: &Node) -> crate::error::Result<Vec<ReplyRead>> {
    let account = node.account();
    let mut replies = vec![];
    for doc in node.store().read_orgs()? {
        let Some(member) = doc.body.member(&account).map(|person| person.id.clone()) else {
            continue;
        };
        for team in doc.body.teams() {
            replies.extend(of_team(node, &doc.body.org, &team.id, &member)?);
        }
    }
    replies.sort_by_key(|reply| clock::parse(&reply.at));
    Ok(replies)
}

fn of_team(node: &Node, org: &Id, team: &Id, member: &Id) -> crate::error::Result<Vec<ReplyRead>> {
    Ok(node
        .store()
        .conversation(org, team)?
        .into_iter()
        .filter(|record| &record.member == member)
        .filter_map(|record| {
            let (id, is_held) = match record.entry {
                RecordEntry::Reply { id, .. } => (id, false),
                RecordEntry::Held { id, .. } => (id, true),
                RecordEntry::Message { .. } => return None,
            };
            Some(ReplyRead {
                org: org.clone(),
                team: team.clone(),
                talk_with: record.participant,
                id,
                at: record.at,
                is_held,
            })
        })
        .collect())
}

/// The label of a team's agent at `talk_with` (`talk_target`, which only an agent has) as the org's signed definition
/// gives it: the view maps `talk_with` to the participant, the participant is an agent of the org in the team's unit
/// (`join_agents` of the team's `people` here, of what its node named for one elsewhere), and the label is that
/// agent's in the definition, made printable. Never the label of the view, which for a team on another node is that
/// node's word. None when the definition gives none: the participant is no agent of the org, none was read, or the
/// definition cannot be read.
pub async fn agent_label(node: &Node, org: &Id, team: &Id, talk_with: &str) -> Option<String> {
    let definition = node.store().load_org(org).ok()??.body;
    let (people, parties) = match node.hosted(org, team) {
        Some(hosted) => {
            let people = views::runtime_view(node, &hosted).await.ok()?.people;
            let parties = views::join_hosted(&definition, &hosted, &people).said();
            (people, parties)
        }
        None => {
            // A label only words a notice: a replica that cannot be read leaves the notice without one.
            let replica = node.store().load_replica(org, team).ok()??;
            let people = replica.view?.people;
            let parties = views::join_replica(
                &definition,
                team,
                &people,
                &replica.agent_parties,
                &replica.person_parties,
            )
            .said();
            (people, parties)
        }
    };
    let name = people
        .into_iter()
        .find(|person| person.talk_target() == Some(talk_with))?
        .id;
    let agent = parties.into_iter().find(|party| party.name == name)?.id;
    definition
        .agents()
        .iter()
        .find(|one| one.id == agent)
        .map(|one| printable(&one.label))
}

/// Runs the push pass when a read kept a reply, so that the member is told within seconds rather than at the next pass;
/// `None` when it kept none (a delivery alone tells nobody).
pub async fn tell_of_replies(
    node: &Node,
    read: &super::RuntimeRead,
) -> crate::error::Result<Option<crate::push::Pass>> {
    if read.replies == 0 {
        return Ok(None);
    }
    crate::push::notify_waiting(node).await.map(Some)
}
