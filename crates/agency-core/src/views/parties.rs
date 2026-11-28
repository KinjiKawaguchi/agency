//! Which of a team's participants are agents of the org (`agents[]` of a definition in units), so that a client can
//! find the participant an agent's card on the org chart is (`TalkableAgent.orgAgent`). Only an agent of the team's own
//! unit is one of its participants (RED-80): the team's node names them from its `people`, and the reader's home node
//! keeps only those its own copy of the definition places in that team's unit, so that no team's node can claim another
//! team's agent and have the owner's words sent to its own.
use crate::config::HostedTeam;
use agency_proto::view::{limits, AgentParty};
use agency_proto::{Id, OrgDefinition};

/// The team's `people` entries whose id is an agent of the team's unit, ordered by name, at most `limits::PEOPLE`.
pub fn agent_parties(definition: &OrgDefinition, hosted: &HostedTeam) -> Vec<AgentParty> {
    let parties = hosted
        .people
        .iter()
        .filter(|(_, id)| is_agent_of(definition, &hosted.team, id))
        .map(|(name, id)| AgentParty {
            name: name.clone(),
            id: id.clone(),
        });
    // `people` is a BTreeMap: its entries come ordered by name.
    parties.take(limits::PEOPLE).collect()
}

/// The parties another node named for `team` that this node's definition places in that team's unit: never on that
/// node's word.
pub fn known_parties(
    definition: &OrgDefinition,
    team: &Id,
    named: &[AgentParty],
) -> Vec<AgentParty> {
    named
        .iter()
        .filter(|party| is_agent_of(definition, team, &party.id))
        .cloned()
        .collect()
}

/// Whether `id` is an agent of the org in the unit of `team` (a team's unit has the team's id).
fn is_agent_of(definition: &OrgDefinition, team: &Id, id: &Id) -> bool {
    definition
        .agents()
        .iter()
        .any(|agent| &agent.id == id && agent.unit.as_ref() == Some(team))
}
