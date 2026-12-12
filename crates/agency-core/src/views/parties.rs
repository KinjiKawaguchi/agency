//! Which of a team's participants are agents of the org (`agents[]` of a definition in units), so that a client can
//! find the participant an agent's card on the org chart is (`TalkableAgent.orgAgent`). Only an agent in the team's
//! reach is one of its participants (RED-80): `OrgDefinition::team_of(agent) == team`, the nearest unit at or above the
//! agent's own that has a team, so that every agent has at most one team that may name it and a team never names an
//! agent below a sub-unit that has a team of its own. The team's node names them from its `people`, and the reader's
//! home node keeps only those its own copy of the definition puts in that team's reach, so that no team's node can claim
//! another team's agent and have the owner's words sent to its own.
//!
//! A participant the runtime lists that is an agent joins the agent whose label or id is its name, with no entry in
//! `people` (`join_agents`); an agent in the reach that no participant is gets a participant that says it is away.
use crate::config::HostedTeam;
use agency_proto::org::printable;
use agency_proto::org_units::Agent;
use agency_proto::view::{
    limits, AgentParty, PersonKind, PersonParty, PersonRole, PersonState, PersonStatus, TeamView,
};
use agency_proto::{Id, OrgDefinition};
use std::collections::BTreeSet;

/// What a hosted team's `people` map says: each runtime name and the id it is given, ordered by name, whether that id
/// is an agent of the org, in the team's reach, or not (`join_agents` keeps the ones that are).
pub fn entries_of(hosted: &HostedTeam) -> Vec<AgentParty> {
    hosted
        .people
        .iter()
        .map(|(name, id)| AgentParty {
            name: name.clone(),
            id: id.clone(),
        })
        .collect()
}

/// What the join of a team's participants to the org's agents gives.
#[derive(Debug, PartialEq, Eq)]
pub struct AgentJoin {
    /// The entries that name an agent in the team's reach, and each participant a label or id joined to an agent
    /// (never one an entry names): at most `limits::PEOPLE`, ordered by name. What a team's node says in its answer.
    /// An agent two of them name is still here; `parties_with_absent` leaves it out.
    pub parties: Vec<AgentParty>,
    /// A participant for each agent in the team's reach that nothing names or matches, which says the agent is away:
    /// the agent's id as its name and no `talkWith`, so that no message and no conversation can name it. Only as many
    /// as fit under `limits::PEOPLE` with the participants of the view, in the order of the agents' ids.
    pub absent: Vec<PersonStatus>,
    /// The names that an entry in the team's reach gives to an agent and `person_parties` gives to a person: one
    /// participant is one party, so the reader says neither pair (`said`, `without_clashing`).
    pub clashing: BTreeSet<String>,
}

/// The join of the participants of `team`'s view to the agents of the org (RED-80).
///
/// `entries` is what the team says, all of it as it came (its `people` entries, or the `agentParties` its node named,
/// before any filter): an entry counts only when its id is an agent in the team's reach, and the participant and the
/// agent an entry names, kept or not, are never matched by label or id, and neither is a participant that
/// `person_parties` names (one participant is one party). A participant of kind agent that no entry names
/// is the agent in the reach, that no entry names, whose label or id is its name, when each is the only one that matches
/// the other (counted over agents, and over participants): two agents that one name matches, or two participants that
/// match one agent, join nothing. An agent in the reach that no entry names and no participant (of any kind) matches
/// by label or id is `absent`, unless its id is a name already in use (a participant, an entry, a person party).
pub fn join_agents(
    definition: &OrgDefinition,
    team: &Id,
    people: &[PersonStatus],
    entries: &[AgentParty],
    person_parties: &[PersonParty],
) -> AgentJoin {
    let reach = agents_in_reach(definition, team);
    let named_agents: BTreeSet<&Id> = entries.iter().map(|entry| &entry.id).collect();
    let spoken_for: BTreeSet<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
    let persons: BTreeSet<&str> = person_parties
        .iter()
        .map(|party| party.name.as_str())
        .collect();
    let is_named_by = |agent: &Agent, person: &PersonStatus| {
        agent.label == person.id || agent.id.as_str() == person.id
    };
    // As the team's node says them: an agent two entries name stays in the list, and the reader takes it out
    // (`unshared`), so that the entries of a shared pair still keep their agent from a label.
    let mut parties: Vec<AgentParty> = entries
        .iter()
        .filter(|entry| reach.iter().any(|agent| agent.id == entry.id))
        .cloned()
        .collect();
    let free: Vec<&Agent> = reach
        .iter()
        .copied()
        .filter(|agent| !named_agents.contains(&agent.id))
        .collect();
    let candidates: Vec<&PersonStatus> = people
        .iter()
        .filter(|person| {
            person.kind == PersonKind::Agent
                && !spoken_for.contains(person.id.as_str())
                && !persons.contains(person.id.as_str())
        })
        .collect();
    for person in &candidates {
        let mut agents = free.iter().filter(|agent| is_named_by(agent, person));
        let (Some(agent), None) = (agents.next(), agents.next()) else {
            continue;
        };
        if candidates
            .iter()
            .filter(|other| is_named_by(agent, other))
            .count()
            == 1
        {
            parties.push(AgentParty {
                name: person.id.clone(),
                id: agent.id.clone(),
            });
        }
    }
    let clashing: BTreeSet<String> = parties
        .iter()
        .filter(|party| persons.contains(party.name.as_str()))
        .map(|party| party.name.clone())
        .collect();
    parties.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
    parties.truncate(limits::PEOPLE);
    // The names a participant added here must not take: a client keys a participant by its name.
    let in_use: BTreeSet<&str> = people
        .iter()
        .map(|person| person.id.as_str())
        .chain(spoken_for.iter().copied())
        .chain(persons.iter().copied())
        .collect();
    let mut not_running: Vec<&Agent> = reach
        .iter()
        .copied()
        .filter(|agent| {
            !named_agents.contains(&agent.id)
                && !people.iter().any(|person| is_named_by(agent, person))
                && !in_use.contains(agent.id.as_str())
        })
        .collect();
    not_running.sort_by(|a, b| a.id.cmp(&b.id));
    not_running.truncate(
        limits::PEOPLE
            .saturating_sub(people.len())
            .min(limits::PEOPLE.saturating_sub(parties.len())),
    );
    AgentJoin {
        parties,
        absent: not_running.into_iter().map(away).collect(),
        clashing,
    }
}

impl AgentJoin {
    /// What the reader says of `parties` (`unshared`): no agent two participants name, no participant that names two
    /// agents, and no participant that `person_parties` also names. The conversation list reads the join through it too, so that it and the chart agree.
    pub fn said(&self) -> Vec<AgentParty> {
        let mut said = unshared(self.parties.clone());
        said.retain(|party| !self.clashing.contains(&party.name));
        said
    }

    /// `persons` without the participants that an entry also gives to an agent: neither is said.
    pub fn without_clashing(&self, persons: Vec<PersonParty>) -> Vec<PersonParty> {
        let mut said = persons;
        said.retain(|party| !self.clashing.contains(&party.name));
        said
    }

    /// What `said` says, and the party of each participant of `absent` (its own id for the name), at most `limits::PEOPLE`, ordered by name: what the reader's
    /// snapshot says of the team beside the view it holds.
    pub fn parties_with_absent(&self) -> Vec<AgentParty> {
        let mut parties = self.said();
        parties.extend(self.absent.iter().filter_map(|person| {
            let id = Id::parse(&person.id).ok()?;
            Some(AgentParty {
                name: person.id.clone(),
                id,
            })
        }));
        parties.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
        parties.truncate(limits::PEOPLE);
        parties
    }
}

/// The join of a team on this node: its participants, its `people` entries and the people of the org it names.
pub fn join_hosted(
    definition: &OrgDefinition,
    hosted: &HostedTeam,
    people: &[PersonStatus],
) -> AgentJoin {
    join_agents(
        definition,
        &hosted.team,
        people,
        &entries_of(hosted),
        &person_parties(definition, hosted),
    )
}

/// The join of a team on another node, from what its node named (`agent_parties`, `person_parties`: never taken on
/// its word, only the ones this node's definition puts in the team).
pub fn join_replica(
    definition: &OrgDefinition,
    team: &Id,
    people: &[PersonStatus],
    agent_parties: &[AgentParty],
    person_parties: &[PersonParty],
) -> AgentJoin {
    let known = known_person_parties(definition, team, person_parties);
    join_agents(definition, team, people, agent_parties, &known)
}

/// `view` with the participants that say an agent is away after the ones the runtime listed. It is the reader's own
/// view of the team, made after the team's answer was read and checked: nothing that is stored, signed or hashed holds
/// them.
pub fn with_absent(view: TeamView, absent: Vec<PersonStatus>) -> TeamView {
    let people = view.people.into_iter().chain(absent).collect();
    TeamView { people, ..view }
}

/// The participant that says `agent` is not running: its id for the name, its label (printable) for the label.
fn away(agent: &Agent) -> PersonStatus {
    PersonStatus {
        id: agent.id.to_string(),
        label: printable(&agent.label),
        kind: PersonKind::Agent,
        role: PersonRole::Member,
        state: PersonState::Away,
        since: None,
        waiting_on: None,
        status: String::new(),
        holding: vec![],
        talk_with: None,
    }
}

/// The agents in `team`'s reach: those the definition's own `team_of` puts in it, so that this and the nearest-team
/// rule of the org are one function.
pub fn agents_in_reach<'a>(definition: &'a OrgDefinition, team: &Id) -> Vec<&'a Agent> {
    definition
        .agents()
        .iter()
        .filter(|agent| definition.team_of(&agent.id).as_ref() == Some(team))
        .collect()
}

/// `parties` without every org agent that more than one participant names (RED-80), and without every participant
/// that names more than one agent: which of them is meant is not known, so none is said, as the list of
/// conversations does not offer either. A team's node could otherwise make such a pair for any agent of the team's
/// reach and have a client put two states on one agent, or one state on two.
pub fn unshared(parties: Vec<AgentParty>) -> Vec<AgentParty> {
    only_pairs(parties, |party| party.name.as_str(), |party| &party.id)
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

/// `parties` without every person that more than one participant names, and without every participant that names
/// more than one person (as `unshared` does for the org's agents).
pub fn unshared_persons(parties: Vec<PersonParty>) -> Vec<PersonParty> {
    only_pairs(parties, |party| party.name.as_str(), |party| &party.id)
}

/// The pairs of `pairs` whose name is in no other pair and whose id is in no other pair.
fn only_pairs<T>(pairs: Vec<T>, name: impl Fn(&T) -> &str, id: impl Fn(&T) -> &Id) -> Vec<T> {
    let kept: Vec<bool> = pairs
        .iter()
        .map(|pair| {
            let same_name = pairs.iter().filter(|other| name(other) == name(pair));
            let same_id = pairs.iter().filter(|other| id(other) == id(pair));
            same_name.count() == 1 && same_id.count() == 1
        })
        .collect();
    pairs
        .into_iter()
        .zip(kept)
        .filter_map(|(pair, is_kept)| is_kept.then_some(pair))
        .collect()
}

/// Whether `id` is a person of the org that the definition puts in `team`.
fn is_person_of(definition: &OrgDefinition, team: &Id, id: &Id) -> bool {
    definition.team_of(id).as_ref() == Some(team)
        && definition.people.iter().any(|person| &person.id == id)
}
