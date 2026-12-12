//! Which names of a team an agent key may act as (docs/protocol.md, "Agent keys"). A key acts as an agent and never as
//! a member, and the node's own record of which a name is, is the team's `people` map: a runtime name mapped to an id
//! of the org. A name that map does not name is an agent's, as the runtime reports it; a name it maps to an agent of
//! the org's definition is an agent's too, so that a team whose agents the owner writes to (they are in `people`) can
//! use its tools. A name mapped to a member of the org, to an id the definition no longer has, or when the node holds
//! no definition to say, is refused: nothing is taken on a guess.
use crate::config::HostedTeam;
use agency_proto::OrgDefinition;

/// Whether a key may act as `name` of `hosted`, given the definition this node holds of its org (none when it holds
/// none, or could not read it).
pub fn may_act_as(definition: Option<&OrgDefinition>, hosted: &HostedTeam, name: &str) -> bool {
    let Some(id) = hosted.people.get(name) else {
        return true;
    };
    let Some(definition) = definition else {
        return false;
    };
    let is_agent = definition.agents().iter().any(|agent| &agent.id == id);
    let is_member = definition.people.iter().any(|person| &person.id == id);
    is_agent && !is_member
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RuntimeCommand;
    use agency_proto::org::{Person, Root};
    use agency_proto::org_units::Agent;
    use agency_proto::{AccountKey, Id};
    use proptest::prelude::*;
    use std::collections::{BTreeMap, BTreeSet};

    fn id(raw: &str) -> Id {
        Id::parse(raw).unwrap()
    }

    /// An org whose agents and whose members have the ids `i<n>` for the given numbers (one id may be both: the
    /// definition refuses it, a node that holds one must still not give it a key), and a hosted team whose `people`
    /// map `Name<k>` to `i<n>`.
    fn built(
        agents: &BTreeSet<u8>,
        members: &BTreeSet<u8>,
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
                .map(|n| Agent::new(id(&format!("i{n}")), "A", None))
                .collect(),
        );
        definition.people = members
            .iter()
            .map(|n| Person::new(id(&format!("i{n}")), "P", id(&format!("i{n}")), key.clone()))
            .collect();
        let named = map
            .iter()
            .map(|(name, to)| (format!("Name{name}"), id(&format!("i{to}"))))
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
        /// For every org and every `people` map, a key may act as a name exactly when no entry names it, or the entry
        /// maps it to an id that is an agent of the definition and not also a member. So (1) a name mapped to a member's id
        /// is never acted as, (2) nor one mapped to an id the definition lacks, and (3) a name no entry names is acted
        /// as, however much it looks like an id of the org (a key is for the runtime's own name).
        #[test]
        fn a_key_acts_as_a_name_exactly_when_the_map_gives_it_no_member_and_no_id_the_org_lacks(
            agents in proptest::collection::btree_set(0u8..6, 0..6),
            members in proptest::collection::btree_set(0u8..6, 0..6),
            map in proptest::collection::btree_map(0u8..8, 0u8..8, 0..8),
        ) {
            let (definition, team) = built(&agents, &members, &map);
            for name in 0u8..10 {
                let found = may_act_as(Some(&definition), &team, &format!("Name{name}"));
                let expected = match map.get(&name) {
                    None => true,
                    Some(to) => agents.contains(to) && !members.contains(to),
                };
                prop_assert_eq!(found, expected, "Name{}", name);
            }
            // Without a definition, only a name the map does not name is acted as.
            for name in 0u8..10 {
                prop_assert_eq!(may_act_as(None, &team, &format!("Name{name}")), !map.contains_key(&name));
            }
        }
    }
}
