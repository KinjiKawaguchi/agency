//! A property over generated definitions in units ("Org definition" in docs/protocol.md, agency#3945): **an id names
//! one party. `validate` (its `seat::validate`) refuses a definition in which an agent id appears twice, or equals the id of a person, and
//! accepts every other set of agents; its refusal names the id and nothing else of the definition.**
//!
//! What is generated: up to four agents, each in no unit, whose ids are taken from a small alphabet that holds the ids
//! of the definition's three people (one an account that only hosts teams) and three others, so that repeats and equal ids come up often. The base definition
//! (three people, no agent) is valid, so a refusal can only be the rule.
//!
//! The oracle is written from the rule, over the generated ids: a definition is refused when an agent has the id of a
//! person or of an agent before it, and the refusal names the first such agent's id.
//!
//! What is assumed: the rest of `validate` accepts the base definition and an agent of any of these ids in no unit.
use agency_proto::keys::AccountKey;
use agency_proto::org::{Person, Root};
use agency_proto::org_units::{lift, Agent, MemberKind};
use agency_proto::{Id, OrgDefinition};
use proptest::prelude::*;

/// The ids of the base definition's people: two persons and `host`, an account that only hosts teams.
const PEOPLE: [&str; 3] = ["alice", "bob", "host"];
const ALPHABET: [&str; 6] = ["alice", "bob", "host", "a", "b", "c"];

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn definition(agents: &[&str]) -> OrgDefinition {
    let root_key = AccountKey::from_seed([1; 32]);
    let root = Root::new(id("alice"), root_key.public());
    let people: Vec<Person> = PEOPLE
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let key = AccountKey::from_seed([index as u8 + 1; 32]);
            let mut person = Person::new(id(name), *name, id(name), key.public());
            if *name == "host" {
                person.kind = Some(MemberKind::Node);
            }
            person
        })
        .collect();
    let base = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        root,
        "2026-12-01T00:00:00Z".into(),
    )
    .with_people(people);
    lift(&base).unwrap().with_agents(
        agents
            .iter()
            .map(|name| Agent::new(id(name), *name, None))
            .collect(),
    )
}

/// The rule: the first agent whose id a person or an earlier agent has.
fn repeated_by_the_rule(agents: &[&str]) -> Option<String> {
    agents
        .iter()
        .enumerate()
        .find(|(at, name)| PEOPLE.contains(name) || agents[..*at].contains(name))
        .map(|(_, name)| (*name).to_owned())
}

#[test]
fn the_base_definition_is_valid() {
    assert_eq!(definition(&[]).validate(), Ok(()));
    assert_eq!(definition(&["a", "b", "c"]).validate(), Ok(()));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn validate_refuses_exactly_a_definition_that_uses_an_id_twice(
        agents in prop::collection::vec(prop::sample::select(ALPHABET.to_vec()), 0..=4),
    ) {
        let said = definition(&agents).validate();
        match repeated_by_the_rule(&agents) {
            None => prop_assert_eq!(said, Ok(()), "{:?}", agents),
            Some(repeated) => {
                let why = said.expect_err("an id used twice is refused");
                prop_assert!(why.starts_with(&format!("{repeated} is the id of more than one")), "{why}");
            }
        }
    }
}
