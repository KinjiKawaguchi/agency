//! A property over generated org trees, participants and entries (agency#3930, RED-80): **a team's participants join
//! the org's agents only inside the team's reach, one participant to one agent, and an agent no participant is, in the
//! reach, gets a participant that says it is away and can be named by nothing.**
//!
//! What is generated: up to seven units in a tree (each under an earlier one or at the top, some with a team of their
//! own), up to eight agents (in a unit, in none, or in a unit the definition does not hold) whose labels and ids come
//! from a small alphabet that collides on purpose (a label equal to another agent's id, two agents of one label),
//! participants of both kinds named from the same alphabet, and entries of the team's `people` that name participants
//! and agents of that alphabet, some of them the same agent twice.
//!
//! The oracle is written from the rules of the issue, not from the code: it climbs the generated table itself (the
//! nearest unit at or above the agent's that has a team), counts matches over agents and over participants, and takes
//! the names an entry speaks for and the agents it names whether the entry is kept or not, and a participant that a person
//! party names is never matched by label. The code under test reads
//! the same rules through `OrgDefinition::team_of` and `join_agents`, so a drift of either from the table fails here.
//!
//! What is assumed: `Id` and `PersonStatus` parse and serialize as they do in the protocol; the reader's snapshot adds
//! `with_absent` to the view after the team's answer was read, and nothing here stores it.
use agency_core::views::{agents_in_reach, join_agents, unshared, unshared_persons};
use agency_proto::org::Root;
use agency_proto::org_units::{lift, Agent, OrgUnit};
use agency_proto::view::{limits, AgentParty, PersonKind, PersonParty, PersonState, PersonStatus};
use agency_proto::{AccountKey, Id, OrgDefinition};
use proptest::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

/// A unit of the table: its index, its parent's index and whether it has a team.
#[derive(Clone, Debug)]
struct UnitRow {
    parent: Option<usize>,
    has_team: bool,
}

/// An agent of the table: its label, and its unit (an index; one past the units is a unit the definition does not hold;
/// none is no unit).
#[derive(Clone, Debug)]
struct AgentRow {
    label: &'static str,
    unit: Option<usize>,
}

const GHOST: usize = 99;

/// The names labels and participants are taken from: labels, the ids of agents (`ag0`..), and one nobody has.
const NAMES: [&str; 7] = ["a", "b", "c", "ag0", "ag1", "ag2", "x"];

fn unit_id(index: usize) -> Id {
    id(&format!("u{index}"))
}

fn agent_id(index: usize) -> Id {
    id(&format!("ag{index}"))
}

fn definition(units: &[UnitRow], agents: &[AgentRow]) -> OrgDefinition {
    let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
    let base = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        root,
        "2026-12-01T00:00:00Z".into(),
    );
    let written: Vec<OrgUnit> = units
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let unit = OrgUnit::new(unit_id(index), format!("Unit {index}"))
                .with_parent(row.parent.map(unit_id));
            if row.has_team {
                unit.with_team(format!("https://n{index}.example.com"))
            } else {
                unit
            }
        })
        .collect();
    let placed: Vec<Agent> = agents
        .iter()
        .enumerate()
        .map(|(index, row)| {
            Agent::new(
                agent_id(index),
                row.label,
                row.unit.map(|unit| {
                    if unit == GHOST {
                        id("no-such-unit")
                    } else {
                        unit_id(unit)
                    }
                }),
            )
        })
        .collect();
    lift(&base).unwrap().with_units(written).with_agents(placed)
}

/// The nearest unit at or above the agent's that has a team, climbing the table.
fn oracle_team(units: &[UnitRow], agent: &AgentRow) -> Option<usize> {
    let mut at = agent.unit.filter(|unit| *unit < units.len())?;
    for _ in 0..=units.len() {
        if units[at].has_team {
            return Some(at);
        }
        at = units[at].parent?;
    }
    None
}

fn person(name: &str, kind: PersonKind) -> PersonStatus {
    let kind = match kind {
        PersonKind::Agent => "agent",
        PersonKind::Human => "human",
    };
    serde_json::from_value(serde_json::json!({
        "id": name, "label": name, "kind": kind, "role": "member", "state": "idle", "status": "", "holding": [],
        "talkWith": name
    }))
    .unwrap()
}

/// What a generated case holds: the table, the participants (unique names) and the entries (unique names).
#[derive(Clone, Debug)]
struct Case {
    units: Vec<UnitRow>,
    agents: Vec<AgentRow>,
    people: Vec<(&'static str, bool)>,
    entries: Vec<(&'static str, &'static str)>,
}

fn units_strategy() -> impl Strategy<Value = Vec<UnitRow>> {
    (1usize..=7).prop_flat_map(|count| {
        (0..count)
            .map(|index| {
                (
                    if index == 0 {
                        Just(None).boxed()
                    } else {
                        prop::option::of(0..index).boxed()
                    },
                    any::<bool>(),
                )
                    .prop_map(|(parent, has_team)| UnitRow { parent, has_team })
            })
            .collect::<Vec<_>>()
    })
}

fn case_strategy() -> impl Strategy<Value = Case> {
    units_strategy().prop_flat_map(|units| {
        let count = units.len();
        let unit = prop_oneof![
            8 => (0..count).prop_map(Some),
            1 => Just(None),
            1 => Just(Some(GHOST)),
        ];
        let agent = (
            prop::sample::select(vec!["a", "b", "c", "ag1", "ag2"]),
            unit,
        )
            .prop_map(|(label, unit)| AgentRow { label, unit });
        let people =
            prop::collection::btree_map(prop::sample::select(NAMES.to_vec()), any::<bool>(), 0..=6)
                .prop_map(|names| names.into_iter().collect::<Vec<_>>());
        let entries = prop::collection::btree_map(
            prop::sample::select(NAMES.to_vec()),
            prop::sample::select(vec!["ag0", "ag1", "ag2", "ag3", "ag4", "alice"]),
            0..=4,
        )
        .prop_map(|entries| entries.into_iter().collect::<Vec<_>>());
        (
            Just(units),
            prop::collection::vec(agent, 0..=8),
            people,
            entries,
        )
            .prop_map(|(units, agents, people, entries)| Case {
                units,
                agents,
                people,
                entries,
            })
    })
}

fn statuses(case: &Case) -> Vec<PersonStatus> {
    case.people
        .iter()
        .map(|(name, is_agent)| {
            person(
                name,
                if *is_agent {
                    PersonKind::Agent
                } else {
                    PersonKind::Human
                },
            )
        })
        .collect()
}

fn entries(case: &Case) -> Vec<AgentParty> {
    case.entries
        .iter()
        .map(|(name, agent)| AgentParty {
            name: (*name).into(),
            id: id(agent),
        })
        .collect()
}

/// The join as the rules of the issue say it, over the table.
fn oracle(
    case: &Case,
    team: usize,
    persons: &BTreeSet<&str>,
) -> (BTreeSet<(String, Id)>, BTreeSet<Id>, BTreeSet<String>) {
    let reach: Vec<usize> = (0..case.agents.len())
        .filter(|index| oracle_team(&case.units, &case.agents[*index]) == Some(team))
        .collect();
    let spoken: BTreeSet<&str> = case.entries.iter().map(|(name, _)| *name).collect();
    let named: BTreeSet<Id> = case.entries.iter().map(|(_, agent)| id(agent)).collect();
    let mut parties: BTreeSet<(String, Id)> = case
        .entries
        .iter()
        .filter(|(_, agent)| reach.iter().any(|index| agent_id(*index) == id(agent)))
        .map(|(name, agent)| ((*name).to_owned(), id(agent)))
        .collect();
    let clash: BTreeSet<String> = parties
        .iter()
        .filter(|(name, _)| persons.contains(name.as_str()))
        .map(|(name, _)| name.clone())
        .collect();
    let matches = |index: usize, name: &str| {
        case.agents[index].label == name || agent_id(index).as_str() == name
    };
    let free: Vec<usize> = reach
        .iter()
        .copied()
        .filter(|index| !named.contains(&agent_id(*index)))
        .collect();
    let candidates: Vec<&str> = case
        .people
        .iter()
        .filter(|(name, is_agent)| *is_agent && !spoken.contains(name) && !persons.contains(name))
        .map(|(name, _)| *name)
        .collect();
    for name in &candidates {
        let agents: Vec<usize> = free
            .iter()
            .copied()
            .filter(|index| matches(*index, name))
            .collect();
        if let [only] = agents[..] {
            if candidates
                .iter()
                .filter(|other| matches(only, other))
                .count()
                == 1
            {
                parties.insert(((*name).to_owned(), agent_id(only)));
            }
        }
    }
    let in_use: BTreeSet<&str> = case
        .people
        .iter()
        .map(|(name, _)| *name)
        .chain(spoken.iter().copied())
        .chain(persons.iter().copied())
        .collect();
    let absent: BTreeSet<Id> = free
        .iter()
        .copied()
        .filter(|index| !case.people.iter().any(|(name, _)| matches(*index, name)))
        .filter(|index| !in_use.contains(agent_id(*index).as_str()))
        .map(agent_id)
        .collect();
    (parties, absent, clash)
}

fn person_parties(persons: &BTreeSet<&str>) -> Vec<PersonParty> {
    persons
        .iter()
        .map(|name| PersonParty {
            name: (*name).into(),
            id: id("alice"),
        })
        .collect()
}

fn joined_with(
    case: &Case,
    team: usize,
    persons: &BTreeSet<&str>,
) -> agency_core::views::AgentJoin {
    let definition = definition(&case.units, &case.agents);
    join_agents(
        &definition,
        &unit_id(team),
        &statuses(case),
        &entries(case),
        &person_parties(persons),
    )
}

fn joined(case: &Case, team: usize) -> agency_core::views::AgentJoin {
    joined_with(case, team, &BTreeSet::new())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// The reach of a team is the agents the table puts under it, and the definition's own `team_of` says the same:
    /// the join and the rule of the org cannot drift. An agent is in the reach of at most one team.
    #[test]
    fn the_reach_is_the_nearest_team_of_the_table_and_no_agent_has_two(case in case_strategy()) {
        let definition = definition(&case.units, &case.agents);
        let mut claimed: BTreeMap<Id, usize> = BTreeMap::new();
        for (team, row) in case.units.iter().enumerate().filter(|(_, row)| row.has_team) {
            let reach: BTreeSet<Id> = agents_in_reach(&definition, &unit_id(team)).iter().map(|agent| agent.id.clone()).collect();
            let expected: BTreeSet<Id> = (0..case.agents.len())
                .filter(|index| oracle_team(&case.units, &case.agents[*index]) == Some(team))
                .map(agent_id)
                .collect();
            prop_assert_eq!(&reach, &expected, "team u{} ({:?})", team, row);
            for agent in reach {
                prop_assert!(claimed.insert(agent, team).is_none(), "two teams reach one agent");
            }
        }
        for index in 0..case.agents.len() {
            let team = definition.team_of(&agent_id(index));
            prop_assert_eq!(team, oracle_team(&case.units, &case.agents[index]).map(unit_id));
        }
    }

    /// The join is what the rules say, for every team of the table: entries in the reach stay, a participant of kind
    /// agent no entry names joins the one agent in the reach no entry names that its name matches, when each is the
    /// other's only match, and the agents nothing names or matches are the away ones.
    #[test]
    fn the_join_is_what_the_rules_of_the_issue_say(
        case in case_strategy(),
        persons in prop::collection::btree_set(prop::sample::select(NAMES.to_vec()), 0..=3),
    ) {
        for team in (0..case.units.len()).filter(|index| case.units[*index].has_team) {
            let join = joined_with(&case, team, &persons);
            let (parties, absent, clash) = oracle(&case, team, &persons);
            prop_assert_eq!(&join.clashing, &clash, "team u{}", team);
            let got: BTreeSet<(String, Id)> = join.parties.iter().map(|party| (party.name.clone(), party.id.clone())).collect();
            prop_assert_eq!(&got, &parties, "team u{}", team);
            prop_assert_eq!(join.parties.len(), got.len(), "no pair twice");
            let away: BTreeSet<Id> = join.absent.iter().map(|one| id(&one.id)).collect();
            prop_assert_eq!(&away, &absent, "team u{}", team);
        }
    }

    /// The reader says a pair only when its name is in no other pair and its agent is in no other pair, whatever
    /// the pairs a team's node sent: an agent two names claim and a name that claims two agents are said of none.
    #[test]
    fn a_name_and_an_agent_are_each_said_in_one_pair_or_in_none(
        pairs in prop::collection::vec((prop::sample::select(NAMES.to_vec()), prop::sample::select(vec!["ag0", "ag1", "ag2", "ag3"])), 0..=8),
    ) {
        let sent: Vec<AgentParty> = pairs.iter().map(|(name, agent)| AgentParty { name: (*name).into(), id: id(agent) }).collect();
        let expected: Vec<AgentParty> = sent
            .iter()
            .filter(|one| {
                sent.iter().filter(|other| other.name == one.name).count() == 1
                    && sent.iter().filter(|other| other.id == one.id).count() == 1
            })
            .cloned()
            .collect();
        prop_assert_eq!(unshared(sent.clone()), expected);
        let persons: Vec<PersonParty> = pairs.iter().map(|(name, agent)| PersonParty { name: (*name).into(), id: id(agent) }).collect();
        let expected: Vec<PersonParty> = persons
            .iter()
            .filter(|one| {
                persons.iter().filter(|other| other.name == one.name).count() == 1
                    && persons.iter().filter(|other| other.id == one.id).count() == 1
            })
            .cloned()
            .collect();
        prop_assert_eq!(unshared_persons(persons), expected);
    }

    /// A name that an entry gives to an agent and `personParties` gives to a person is said in neither list: one
    /// participant is one party. The persons said are the ones given, less the names that clash.
    #[test]
    fn a_name_that_both_lists_give_is_said_in_neither(
        case in case_strategy(),
        persons in prop::collection::btree_set(prop::sample::select(NAMES.to_vec()), 0..=3),
    ) {
        for team in (0..case.units.len()).filter(|index| case.units[*index].has_team) {
            let join = joined_with(&case, team, &persons);
            let (_, _, clash) = oracle(&case, team, &persons);
            for party in join.said() {
                prop_assert!(!persons.contains(party.name.as_str()), "{party:?} is a person's too");
            }
            let expected: BTreeSet<&str> = persons.iter().copied().filter(|name| !clash.contains(*name)).collect();
            let given = person_parties(&persons);
            let said: BTreeSet<String> = join.without_clashing(given).into_iter().map(|party| party.name).collect();
            let said: BTreeSet<&str> = said.iter().map(String::as_str).collect();
            prop_assert_eq!(said, expected, "team u{}", team);
        }
    }

    /// Every party names an agent in the team's reach, a participant is one agent and an agent one participant among
    /// the pairs a label or an id made, and the shared pairs an entry made are left out by the reader.
    #[test]
    fn a_party_never_leaves_the_reach_and_the_reader_keeps_one_participant_to_an_agent(case in case_strategy()) {
        for team in (0..case.units.len()).filter(|index| case.units[*index].has_team) {
            let definition = definition(&case.units, &case.agents);
            let join = joined(&case, team);
            let reach: BTreeSet<Id> = agents_in_reach(&definition, &unit_id(team)).iter().map(|agent| agent.id.clone()).collect();
            for party in join.parties_with_absent() {
                prop_assert!(reach.contains(&party.id), "{party:?} is outside the reach of u{team}");
            }
            let seen = join.parties_with_absent();
            let names: BTreeSet<&str> = seen.iter().map(|party| party.name.as_str()).collect();
            let agents: BTreeSet<&Id> = seen.iter().map(|party| &party.id).collect();
            prop_assert_eq!(names.len(), seen.len(), "a participant is one agent");
            prop_assert_eq!(agents.len(), seen.len(), "an agent is one participant");
        }
    }

    /// A participant added for an agent that is away never takes the name of a participant, an entry or a person
    /// party, never takes a `talkWith`, is of kind agent and of state away, and the agent it is for matched nothing.
    #[test]
    fn an_away_participant_collides_with_nothing_and_cannot_be_talked_to(case in case_strategy()) {
        for team in (0..case.units.len()).filter(|index| case.units[*index].has_team) {
            let join = joined(&case, team);
            let listed: BTreeSet<&str> = case.people.iter().map(|(name, _)| *name).collect();
            let spoken: BTreeSet<&str> = case.entries.iter().map(|(name, _)| *name).collect();
            for one in &join.absent {
                prop_assert!(!listed.contains(one.id.as_str()) && !spoken.contains(one.id.as_str()));
                prop_assert_eq!((one.kind, one.state, one.talk_with.as_deref()), (PersonKind::Agent, PersonState::Away, None));
                prop_assert!(case.agents.iter().enumerate().all(|(index, row)| {
                    agent_id(index) != id(&one.id) || (!listed.contains(row.label) && !listed.contains(one.id.as_str()))
                }), "{one:?} had a participant that matched it");
            }
            let names: BTreeSet<&String> = join.absent.iter().map(|one| &one.id).collect();
            prop_assert_eq!(names.len(), join.absent.len(), "one away participant to an agent");
        }
    }

    /// The join is a function of sets: the order of the participants, the entries and the agents does not change it,
    /// and the reader that joins what the team's node said (the entries in the reach, and the pairs a label made) gets
    /// the join the team's node made.
    #[test]
    fn the_join_does_not_depend_on_order_and_the_reader_agrees_with_the_teams_node(case in case_strategy(), seed in any::<u64>()) {
        for team in (0..case.units.len()).filter(|index| case.units[*index].has_team) {
            let one = joined(&case, team);
            let mut turned = case.clone();
            let rotate = |len: usize| if len == 0 { 0 } else { (seed as usize) % len };
            let (p, e) = (rotate(turned.people.len()), rotate(turned.entries.len()));
            turned.people.rotate_left(p);
            turned.entries.rotate_left(e);
            turned.people.reverse();
            turned.entries.reverse();
            let definition = {
                // The same agents (same ids) in another order.
                let base = definition(&case.units, &case.agents);
                let mut placed: Vec<Agent> = base.agents().to_vec();
                let at = rotate(placed.len());
                placed.rotate_left(at);
                placed.reverse();
                base.with_agents(placed)
            };
            let two = join_agents(&definition, &unit_id(team), &statuses(&turned), &entries(&turned), &[]);
            prop_assert_eq!(&one, &two, "team u{}", team);
            // The reader holds what the team's node said: the entries in the reach it sent and the pairs it joined. An entry
            // outside the reach is not sent, so the case is cut to the entries inside it.
            let reach: BTreeSet<Id> = agents_in_reach(&definition, &unit_id(team)).iter().map(|agent| agent.id.clone()).collect();
            let mut inside = case.clone();
            inside.entries.retain(|(_, agent)| reach.contains(&id(agent)));
            let theirs = join_agents(&definition, &unit_id(team), &statuses(&inside), &entries(&inside), &[]);
            let said: Vec<AgentParty> = theirs.parties.clone();
            let home = join_agents(&definition, &unit_id(team), &statuses(&inside), &said, &[]);
            prop_assert_eq!(&theirs, &home, "the home node's join of what the team said, team u{}", team);
        }
    }

    /// An entry the team dropped or the reader took out as shared still keeps its participant's name and its agent from
    /// a label: a pair of entries that name one agent never frees it.
    #[test]
    fn a_shared_pair_of_entries_never_frees_its_agent_for_a_label(case in case_strategy()) {
        for team in (0..case.units.len()).filter(|index| case.units[*index].has_team) {
            let join = joined(&case, team);
            let named: BTreeSet<Id> = case.entries.iter().map(|(_, agent)| id(agent)).collect();
            let spoken: BTreeSet<&str> = case.entries.iter().map(|(name, _)| *name).collect();
            let entry_pairs: BTreeSet<(&str, Id)> = case.entries.iter().map(|(name, agent)| (*name, id(agent))).collect();
            for party in &join.parties {
                let from_entry = entry_pairs.contains(&(party.name.as_str(), party.id.clone()));
                if !from_entry {
                    prop_assert!(!named.contains(&party.id), "{party:?}: an entry names that agent");
                    prop_assert!(!spoken.contains(party.name.as_str()), "{party:?}: an entry speaks for that participant");
                }
            }
            // What the reader shows has no agent twice.
            let shown = unshared(join.parties.clone());
            let agents: BTreeSet<&Id> = shown.iter().map(|party| &party.id).collect();
            prop_assert_eq!(agents.len(), shown.len());
        }
    }
}

fn many_agents(count: usize, unit: Option<usize>) -> Vec<AgentRow> {
    (0..count).map(|_| AgentRow { label: "z", unit }).collect()
}

#[test]
fn more_agents_away_than_the_view_may_hold_are_left_out_after_the_runtimes_participants_and_in_the_order_of_their_ids(
) {
    let units = vec![UnitRow {
        parent: None,
        has_team: true,
    }];
    // Two hundred and fifty agents in the reach, none listed; the runtime lists sixty people (none of them an agent).
    let agents = many_agents(250, Some(0));
    let people: Vec<(&'static str, bool)> = vec![("x", false)];
    let case = Case {
        units,
        agents,
        people,
        entries: vec![],
    };
    let join = joined(&case, 0);
    assert_eq!(
        join.absent.len(),
        limits::PEOPLE - 1,
        "the view's own limit holds with the runtime's participant"
    );
    let ids: Vec<String> = join.absent.iter().map(|one| one.id.clone()).collect();
    let mut sorted = ids.clone();
    sorted.sort();
    assert_eq!(ids, sorted, "in the order of the agents' ids");
    assert!(join.parties_with_absent().len() <= limits::PEOPLE);
    assert!(join.absent.iter().all(|one| one.talk_with.is_none()));
}

#[test]
fn a_person_party_that_has_the_name_of_an_agent_keeps_the_away_participant_from_taking_it() {
    let units = vec![UnitRow {
        parent: None,
        has_team: true,
    }];
    let case = Case {
        units,
        agents: vec![AgentRow {
            label: "z",
            unit: Some(0),
        }],
        people: vec![],
        entries: vec![],
    };
    let definition = definition(&case.units, &case.agents);
    let party = PersonParty {
        name: "ag0".into(),
        id: id("alice"),
    };
    let join = join_agents(&definition, &unit_id(0), &[], &[], &[party]);
    assert!(
        join.absent.is_empty(),
        "the name ag0 is a person party's: {join:?}"
    );
    let join = join_agents(&definition, &unit_id(0), &[], &[], &[]);
    assert_eq!(join.absent.len(), 1);
}

#[test]
fn an_agent_whose_label_and_id_are_both_the_name_is_one_match_and_two_agents_one_of_each_are_two() {
    let units = vec![UnitRow {
        parent: None,
        has_team: true,
    }];
    let one = Case {
        units: units.clone(),
        // `ag0` is the id of the first agent and, as a label, of the first too.
        agents: vec![AgentRow {
            label: "ag0",
            unit: Some(0),
        }],
        people: vec![("ag0", true)],
        entries: vec![],
    };
    assert_eq!(
        joined(&one, 0).parties,
        vec![AgentParty {
            name: "ag0".into(),
            id: id("ag0")
        }]
    );
    // The second agent is labelled with the first one's id: the name `ag0` matches two agents.
    let two = Case {
        units,
        agents: vec![
            AgentRow {
                label: "b",
                unit: Some(0),
            },
            AgentRow {
                label: "ag0",
                unit: Some(0),
            },
        ],
        people: vec![("ag0", true)],
        entries: vec![],
    };
    let join = joined(&two, 0);
    assert!(
        join.parties.is_empty(),
        "ag0 is the id of one agent and the label of another: {join:?}"
    );
    assert!(
        join.absent
            .iter()
            .all(|one| one.id != "ag0" && one.id != "ag1"),
        "both may be running as ag0: {join:?}"
    );
}

#[test]
fn a_participant_that_a_person_party_names_is_never_joined_to_an_agent_by_its_label() {
    let case = Case {
        units: vec![UnitRow {
            parent: None,
            has_team: true,
        }],
        agents: vec![AgentRow {
            label: "a",
            unit: Some(0),
        }],
        people: vec![("a", true)],
        entries: vec![],
    };
    let alone = joined(&case, 0);
    assert_eq!(
        alone.parties,
        vec![AgentParty {
            name: "a".into(),
            id: id("ag0")
        }]
    );
    let named = joined_with(&case, 0, &BTreeSet::from(["a"]));
    assert!(named.parties.is_empty(), "{named:?}");
    assert!(
        named.absent.is_empty(),
        "the participant still matches it: {named:?}"
    );
}

#[test]
fn a_participant_that_two_entries_give_to_two_agents_is_said_of_neither_and_frees_neither_for_a_label(
) {
    let case = Case {
        units: vec![UnitRow {
            parent: None,
            has_team: true,
        }],
        agents: vec![
            AgentRow {
                label: "a",
                unit: Some(0),
            },
            AgentRow {
                label: "b",
                unit: Some(0),
            },
        ],
        people: vec![("x", true), ("a", true)],
        entries: vec![("x", "ag0"), ("x", "ag1")],
    };
    let join = joined(&case, 0);
    assert_eq!(join.parties.len(), 2, "as the team's node said them");
    assert!(join.said().is_empty(), "{:?}", join.said());
    assert!(join.parties_with_absent().is_empty());
    assert!(join.absent.is_empty(), "both agents are named: {join:?}");
}
