//! Stub of #823's reads, which replace this file when that branch lands: the replies the home node read back for its
//! own account, and an agent's label. Here they read only the team node's own records and the team's replica.
use super::RecordEntry;
use crate::node::Node;
use agency_proto::Id;

/// A reply (or a held one) to the node's own account, with no text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplyRead {
    pub org: Id,
    pub team: Id,
    pub talk_with: String,
    pub id: String,
    pub at: String,
    pub is_held: bool,
}

/// The replies to the node's account in every team it belongs to, oldest first in each team.
pub fn replies_for(node: &Node) -> Vec<ReplyRead> {
    let account = node.account();
    let mut all = vec![];
    for doc in node.store().orgs() {
        let Some(person) = doc.body.member(&account) else {
            continue;
        };
        for place in doc.body.teams() {
            let records = node.store().conversation(&doc.body.org, &place.id);
            all.extend(
                records
                    .into_iter()
                    .filter(|record| record.member == person.id)
                    .filter_map(|record| {
                        let (id, is_held) = match record.entry {
                            RecordEntry::Reply { id, .. } => (id, false),
                            RecordEntry::Held { id, .. } => (id, true),
                            RecordEntry::Message { .. } => return None,
                        };
                        Some(ReplyRead {
                            org: doc.body.org.clone(),
                            team: place.id.clone(),
                            talk_with: record.participant,
                            id,
                            at: record.at,
                            is_held,
                        })
                    }),
            );
        }
    }
    all
}

/// The printable label of the agent `talk_with` of a team, from its runtime's view when the node hosts the team, else
/// from the team's replica; `None` when it was not read or does not offer that agent.
pub async fn agent_label(node: &Node, org: &Id, team: &Id, talk_with: &str) -> Option<String> {
    let view = match node.hosted(org, team) {
        Some(hosted) => crate::views::runtime_view(node, &hosted).await.ok()?,
        None => node.store().load_replica(org, team)?.view?,
    };
    view.people
        .iter()
        .find(|person| person.talk_target() == Some(talk_with))
        .map(|person| agency_proto::org::printable(&person.label))
}
