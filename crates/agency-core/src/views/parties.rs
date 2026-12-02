//! Which of a team's participants are agents of the org (`agents[]` of a definition in units), so that a client can
//! find the participant an agent's card on the org chart is (`TalkableAgent.orgAgent`). Only an agent of the team's own
//! unit is one of its participants (RED-80): the team's node names them from its `people`, and the reader's home node
//! keeps only those its own copy of the definition places in that team's unit, so that no team's node can claim another
//! team's agent and have the owner's words sent to its own.
use crate::config::HostedTeam;
use agency_proto::view::{limits, AgentParty, PersonParty};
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

/// `parties` without every org agent that more than one participant names (RED-80): which of them is the agent is not
/// known, so neither is said, as the list of conversations does not offer either. A team's node could otherwise make
/// such a pair for any agent of the team's unit and have a client put two states on one agent.
pub fn unshared(parties: Vec<AgentParty>) -> Vec<AgentParty> {
    let named = |id: &Id| parties.iter().filter(|party| &party.id == id).count();
    let shared: Vec<Id> = parties
        .iter()
        .filter(|party| named(&party.id) > 1)
        .map(|party| party.id.clone())
        .collect();
    parties
        .into_iter()
        .filter(|party| !shared.contains(&party.id))
        .collect()
}

/// The team's participants that are people of the org (`personParties`): its `people` entries, and `owner` for the
/// team's owner when no entry names them, whose id is a person the org puts in this team (`OrgDefinition::team_of`),
/// ordered by name, at most `limits::PEOPLE`.
pub fn person_parties(definition: &OrgDefinition, hosted: &HostedTeam) -> Vec<PersonParty> {
    // The owner is the participant `owner` unless the map names someone else by that name, or names the owner
    // under another: one participant is never two persons, and one person is never two participants.
    let owner = (!hosted.people.values().any(|id| id == &hosted.owner)
        && !hosted.people.contains_key("owner"))
    .then(|| ("owner".to_owned(), hosted.owner.clone()));
    let mut parties: Vec<PersonParty> = hosted
        .people
        .iter()
        .map(|(name, id)| (name.clone(), id.clone()))
        .chain(owner)
        .filter(|(_, id)| is_person_of(definition, &hosted.team, id))
        .map(|(name, id)| PersonParty { name, id })
        .collect();
    parties.sort_by(|a, b| a.name.cmp(&b.name));
    parties.truncate(limits::PEOPLE);
    parties
}

/// The parties another node named for `team` that this node's definition puts in that team: never on that node's
/// word.
pub fn known_person_parties(
    definition: &OrgDefinition,
    team: &Id,
    named: &[PersonParty],
) -> Vec<PersonParty> {
    named
        .iter()
        .filter(|party| is_person_of(definition, team, &party.id))
        .cloned()
        .collect()
}

/// `parties` without every person that more than one participant names: which of them is the person is not known, so
/// neither is said (as `unshared` does for the org's agents).
pub fn unshared_persons(parties: Vec<PersonParty>) -> Vec<PersonParty> {
    let named = |id: &Id| parties.iter().filter(|party| &party.id == id).count();
    let shared: Vec<Id> = parties
        .iter()
        .filter(|party| named(&party.id) > 1)
        .map(|party| party.id.clone())
        .collect();
    parties
        .into_iter()
        .filter(|party| !shared.contains(&party.id))
        .collect()
}

/// Whether `id` is a person of the org that the definition puts in `team`.
fn is_person_of(definition: &OrgDefinition, team: &Id, id: &Id) -> bool {
    definition.team_of(id).as_ref() == Some(team)
        && definition.people.iter().any(|person| &person.id == id)
}

/// Whether `id` is an agent of the org in the unit of `team` (a team's unit has the team's id).
fn is_agent_of(definition: &OrgDefinition, team: &Id, id: &Id) -> bool {
    definition
        .agents()
        .iter()
        .any(|agent| &agent.id == id && agent.unit.as_ref() == Some(team))
}
