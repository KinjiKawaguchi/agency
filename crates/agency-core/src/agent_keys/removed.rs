//! A participant the org has taken out (agency#2024, "removing the agent ends its delegation"): the node's own names
//! for a team's participants are its `people` (a runtime name mapped to an org id), so a participant is removed when
//! its name is mapped to an id that the org's definition no longer has as an agent or a person. The names are matched
//! through that map and never by comparing a runtime name with an id: `RelayTechLead` is the org's `relaytechlead`.
//! What the node does about one is what it does at each use (a call is refused, a message is not told again, a
//! message to it is not taken), so it needs no step at the removal and stays right for a version this node reads
//! later or again.
use crate::config::HostedTeam;
use crate::node::Node;
use agency_proto::{Id, OrgDefinition};

/// What the org's definition says of a participant of a hosted team.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mapping {
    /// The team's `people` do not name it: the org's ids do not reach it, and nothing is done about it.
    Unmapped,
    /// It is mapped to this id, which the definition has.
    Present(Id),
    /// It is mapped to this id, which the definition no longer has.
    Removed(Id),
}

impl Mapping {
    pub fn is_removed(&self) -> bool {
        matches!(self, Self::Removed(_))
    }
}

/// How `name`, a participant of `hosted`, stands in `definition`.
pub fn mapping_of(definition: &OrgDefinition, hosted: &HostedTeam, name: &str) -> Mapping {
    let Some(id) = hosted.people.get(name) else {
        return Mapping::Unmapped;
    };
    let is_agent = definition.agents().iter().any(|agent| &agent.id == id);
    let is_person = definition.people.iter().any(|person| &person.id == id);
    if is_agent || is_person {
        Mapping::Present(id.clone())
    } else {
        Mapping::Removed(id.clone())
    }
}

/// How `name` of `team` of `org` stands in the definition this node holds. A team this node does not serve
/// (`Node::hosted`), and an org it keeps no definition of, give `Unmapped`: nothing is ended on a guess. A definition
/// that cannot be read is an error, so that nothing is taken on a guess either.
pub fn mapping_here(node: &Node, org: &Id, team: &Id, name: &str) -> crate::error::Result<Mapping> {
    let Some(doc) = node.store().load_org(org)? else {
        return Ok(Mapping::Unmapped);
    };
    let Some(hosted) = node.hosted(org, team) else {
        return Ok(Mapping::Unmapped);
    };
    Ok(mapping_of(&doc.body, &hosted, name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RuntimeCommand;
    use agency_proto::org::{Person, Root};
    use agency_proto::org_units::Agent;
    use agency_proto::AccountKey;
    use proptest::prelude::*;
    use std::collections::{BTreeMap, BTreeSet};

    fn id(raw: &str) -> Id {
        Id::parse(raw).unwrap()
    }

    /// An org whose agents and people have these ids, and a hosted team whose `people` map these names to ids.
    fn built(
        agents: &BTreeSet<u8>,
        people: &BTreeSet<u8>,
        map: &BTreeMap<u8, u8>,
    ) -> (OrgDefinition, HostedTeam) {
        let key = AccountKey::from_seed([1; 32]).public();
        let mut definition = OrgDefinition::new(
            id("acme"),
            "Acme".into(),
            Root::new(id("alice"), key.clone()),
            "2026-12-01T00:00:00Z".into(),
        )
        .with_agents(
            agents
                .iter()
                .map(|n| Agent::new(id(&format!("a{n}")), "A", None))
                .collect(),
        );
        definition.people = people
            .iter()
            .map(|n| Person::new(id(&format!("p{n}")), "P", id(&format!("p{n}")), key.clone()))
            .collect();
        let named = map
            .iter()
            .map(|(name, to)| {
                (
                    format!("Name{name}"),
                    id(&format!(
                        "{}{}",
                        if to % 2 == 0 { "a" } else { "p" },
                        to / 2
                    )),
                )
            })
            .collect();
        let team = HostedTeam::new(
            id("acme"),
            id("app"),
            id("alice"),
            RuntimeCommand::of(vec!["true".into()]),
        )
        .with_people(named);
        (definition, team)
    }

    proptest! {
        /// For every org and every `people` map: a name no entry names is `Unmapped`, however much it looks like an id of
        /// the org; a name an entry names is `Removed` exactly when its id is neither an agent's nor a person's of the
        /// definition, and `Present` otherwise, with the id of the entry.
        #[test]
        fn a_participant_is_removed_exactly_when_the_map_names_it_and_the_org_lacks_its_id(
            agents in proptest::collection::btree_set(0u8..6, 0..6),
            people in proptest::collection::btree_set(0u8..6, 0..6),
            map in proptest::collection::btree_map(0u8..8, 0u8..12, 0..8),
        ) {
            let (definition, team) = built(&agents, &people, &map);
            for name in 0u8..10 {
                let found = mapping_of(&definition, &team, &format!("Name{name}"));
                let expected = match map.get(&name) {
                    None => Mapping::Unmapped,
                    Some(to) => {
                        let target = id(&format!("{}{}", if to % 2 == 0 { "a" } else { "p" }, to / 2));
                        let is_there = if to % 2 == 0 { agents.contains(&(to / 2)) } else { people.contains(&(to / 2)) };
                        if is_there { Mapping::Present(target) } else { Mapping::Removed(target) }
                    }
                };
                // What the callers ask (a message is not taken, not told again) is `is_removed`, which holds for `Removed` only.
                prop_assert_eq!(found.is_removed(), matches!(expected, Mapping::Removed(_)));
                prop_assert_eq!(found, expected);
            }
            // A runtime name that spells an id of the org is never matched by spelling.
            for id_of_the_org in agents.iter().map(|n| format!("a{n}")).chain(people.iter().map(|n| format!("p{n}"))) {
                prop_assert_eq!(mapping_of(&definition, &team, &id_of_the_org), Mapping::Unmapped);
            }
        }
    }
}
