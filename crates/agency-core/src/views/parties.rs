//! Which of a team's participants are agents of the org (`agents[]` of a definition in units), so that a client can
//! find the participant an agent's card on the org chart is (`TalkableAgent.orgAgent`). The team's node names them from
//! its `people`; the reader's home node keeps only those its own copy of the definition lists as agents.
use crate::config::HostedTeam;
use agency_proto::view::{limits, AgentParty};
use agency_proto::OrgDefinition;

/// The team's `people` entries whose id is an agent of the org, ordered by name, at most `limits::PEOPLE`.
pub fn agent_parties(definition: &OrgDefinition, hosted: &HostedTeam) -> Vec<AgentParty> {
    let parties = hosted
        .people
        .iter()
        .filter(|(_, id)| is_org_agent(definition, id))
        .map(|(name, id)| AgentParty {
            name: name.clone(),
            id: id.clone(),
        });
    // `people` is a BTreeMap: its entries come ordered by name.
    parties.take(limits::PEOPLE).collect()
}

/// The parties another node named that this node's definition lists as agents of the org: never on that node's word.
pub fn known_parties(definition: &OrgDefinition, named: &[AgentParty]) -> Vec<AgentParty> {
    named
        .iter()
        .filter(|party| is_org_agent(definition, &party.id))
        .cloned()
        .collect()
}

fn is_org_agent(definition: &OrgDefinition, id: &agency_proto::Id) -> bool {
    definition.agents().iter().any(|agent| &agent.id == id)
}
