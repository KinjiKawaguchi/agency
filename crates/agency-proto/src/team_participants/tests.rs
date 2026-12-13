use super::*;
use crate::keys::AccountKey;
use crate::org::{Person, Root};
use crate::org_units::{Agent, MemberKind, UNIT_SHAPE};
use crate::seat::{External, Seat};

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn person(name: &str, seed: u8) -> Person {
    let key = AccountKey::from_seed([seed; 32]).public();
    Person::new(id(name), name, id(name), key)
}

/// acme in units: the team `app`, the agent `lead` in it, the people alice and bob, the node account `host`, the seat
/// `finance` and the external party `counsel`.
fn acme() -> OrgDefinition {
    let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
    let mut org = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        root,
        "2026-11-28T00:00:00Z".into(),
    );
    org.shape = Some(UNIT_SHAPE);
    org.units = vec![OrgUnit::new(id("app"), "App").with_team("https://one.example.com")];
    org.agents = vec![Agent::new(id("lead"), "Lead", Some(id("app")))];
    org.seats = vec![Seat::new(id("finance"), "Finance")];
    org.externals = vec![External {
        id: id("counsel"),
        label: "Counsel".into(),
        ask_about: vec![],
        relays: vec![id("alice")],
        added_by: None,
    }];
    let mut host = person("host", 3);
    host.kind = Some(MemberKind::Node);
    org.with_people(vec![person("alice", 1), person("bob", 2), host])
}

fn naming(owner: &str, participants: &[(&str, &str)]) -> OrgDefinition {
    let named = participants
        .iter()
        .map(|(name, one)| (id(name), id(one)))
        .collect();
    let mut org = acme();
    org.units[0] = org.units[0].clone().with_parties(Some((id(owner), named)));
    org
}

fn refusal(org: &OrgDefinition) -> String {
    org.validate_any_shape().unwrap_err()
}

#[test]
fn a_team_that_names_its_owner_and_participants_is_read_from_the_definition() {
    let org = naming(
        "bob",
        &[
            ("lead", "lead"),
            ("alice", "alice"),
            ("books", "finance"),
            ("law", "counsel"),
        ],
    );
    assert_eq!(org.validate_any_shape(), Ok(()));
    let parties = org.team_parties(&id("app")).unwrap();
    assert_eq!(parties.owner, &id("bob"));
    assert_eq!(parties.participants.get(&id("lead")), Some(&id("lead")));
    assert_eq!(parties.participants.len(), 4);
}

#[test]
fn a_team_that_names_no_owner_is_not_described() {
    assert_eq!(acme().team_parties(&id("app")), None);
    assert_eq!(naming("bob", &[]).team_parties(&id("nowhere")), None);
    let owned = naming("bob", &[]);
    assert_eq!(
        owned
            .team_parties(&id("app"))
            .map(|one| one.participants.len()),
        Some(0),
        "an owner with no participants describes the team: its participants are none"
    );
}

#[test]
fn a_team_is_written_with_no_parties_until_they_are_named() {
    let json = serde_json::to_value(&acme().units[0]).unwrap();
    assert_eq!(
        json["team"],
        serde_json::json!({ "node": "https://one.example.com" })
    );
    let named = naming("bob", &[("lead", "lead")]);
    let json = serde_json::to_value(&named.units[0]).unwrap();
    assert_eq!(
        json["team"],
        serde_json::json!({ "node": "https://one.example.com", "owner": "bob", "participants": { "lead": "lead" } })
    );
}

#[test]
fn participants_with_no_owner_are_refused() {
    let mut org = acme();
    let team = org.units[0].team.clone().unwrap();
    org.units[0].team = Some(UnitTeam {
        participants: BTreeMap::from([(id("lead"), id("lead"))]),
        ..team
    });
    assert!(
        refusal(&org).contains("participants and no owner"),
        "{}",
        refusal(&org)
    );
}

#[test]
fn an_owner_who_is_no_member_is_refused() {
    for owner in ["lead", "host", "finance", "nobody"] {
        let why = refusal(&naming(owner, &[]));
        assert!(
            why.contains(&format!("its owner {owner} is not a member")),
            "{owner}: {why}"
        );
    }
}

#[test]
fn a_participant_who_is_no_party_of_the_org_is_refused() {
    for one in ["host", "nobody"] {
        let why = refusal(&naming("bob", &[("someone", one)]));
        assert!(
            why.contains(&format!("its participant someone is {one}")),
            "{one}: {why}"
        );
    }
}

#[test]
fn a_seat_that_a_person_took_may_take_part() {
    let mut org = naming("bob", &[("books", "old-seat")]);
    assert!(refusal(&org).contains("old-seat"));
    org.people[1].formerly = vec![id("old-seat")];
    assert_eq!(org.validate_any_shape(), Ok(()));
}

#[test]
fn a_name_the_runtime_keeps_is_refused() {
    for name in RESERVED_NAMES {
        let why = refusal(&naming("bob", &[(name, "lead")]));
        assert!(
            why.contains(&format!("{name} is a name the team's runtime keeps")),
            "{why}"
        );
    }
}

#[test]
fn a_team_names_at_most_its_limit_of_participants() {
    let names: Vec<String> = (0..=MAX_TEAM_PARTICIPANTS)
        .map(|n| format!("p{n}"))
        .collect();
    // An org has at most 500 agents, so the one past the limit is a member.
    let all: Vec<(&str, &str)> = names
        .iter()
        .map(|name| match name.as_str() {
            "p500" => (name.as_str(), "alice"),
            other => (other, other),
        })
        .collect();
    let with_agents = |count: usize| {
        let mut org = naming("bob", &all[..count]);
        org.agents = names[..MAX_TEAM_PARTICIPANTS]
            .iter()
            .map(|name| Agent::new(id(name), name, Some(id("app"))))
            .collect();
        org
    };
    assert!(refusal(&with_agents(MAX_TEAM_PARTICIPANTS + 1)).contains("more than"));
    assert_eq!(
        with_agents(MAX_TEAM_PARTICIPANTS).validate_any_shape(),
        Ok(())
    );
}

#[test]
fn a_unit_with_no_team_takes_no_parties() {
    let unit = OrgUnit::new(id("dev"), "Dev").with_parties(Some((id("bob"), BTreeMap::new())));
    assert_eq!(unit.team, None);
}

#[test]
fn one_id_under_two_names_is_refused() {
    for one in ["lead", "alice", "finance"] {
        let why = refusal(&naming("bob", &[("first", one), ("second", one)]));
        assert!(
            why.contains(&format!("it names {one} under two participant names")),
            "{one}: {why}"
        );
    }
    assert_eq!(
        naming("bob", &[("first", "lead"), ("second", "alice")]).validate_any_shape(),
        Ok(())
    );
}

/// acme with the units `dev` (no team) above `web` (a team) above `app` (the team named), and `ops` (no team) beside
/// them, and the agent `other` in `unit`.
fn with_an_agent_in(unit: Option<&str>) -> OrgDefinition {
    let mut org = naming("bob", &[("helper", "other")]);
    org.units[0].parent = Some(id("web"));
    org.units.push(OrgUnit::new(id("dev"), "Dev"));
    org.units.push(
        OrgUnit::new(id("web"), "Web")
            .with_parent(Some(id("dev")))
            .with_team("https://two.example.com"),
    );
    org.units.push(OrgUnit::new(id("ops"), "Ops"));
    org.agents
        .push(Agent::new(id("other"), "Other", unit.map(id)));
    org
}

#[test]
fn an_agent_takes_part_only_within_the_teams_reach() {
    // `dev` runs no team and is above `app`, even with the team `web` between them.
    for unit in [None, Some("app"), Some("dev")] {
        assert_eq!(
            with_an_agent_in(unit).validate_any_shape(),
            Ok(()),
            "{unit:?}"
        );
    }
    // `web` is another team, above `app`; `ops` is beside it.
    for unit in ["web", "ops"] {
        let why = refusal(&with_an_agent_in(Some(unit)));
        assert!(
            why.contains(
                "its participant helper is other, which is no party of the org nor an agent within"
            ),
            "{unit}: {why}"
        );
    }
}

/// The property of the validator over generated definitions: a team's participants are taken exactly when each is a
/// member of the org (or a seat one took), a seat, an external party, or an agent within the team's reach, and no id
/// is named twice. The units are a chain `u0` above `u1` above `u2` above the team `app`, and `ops` beside them, each
/// of the four a team or not; each agent sits in one of them, in `app`, or in none. The oracle takes as the reach `app`
/// itself, no unit, and each unit above `app` that runs no team. Assumed: the owner `bob` is a member, and the names are
/// ids no runtime keeps.
mod generated {
    use super::*;
    use proptest::prelude::*;

    const ABOVE: [&str; 3] = ["u0", "u1", "u2"];
    const AGENTS: [&str; 4] = ["a0", "a1", "a2", "a3"];
    const POOL: [&str; 10] = [
        "alice", "bob", "host", "finance", "counsel", "nobody", "a0", "a1", "a2", "a3",
    ];

    fn unit_choice() -> impl Strategy<Value = Option<&'static str>> {
        prop::sample::select(vec![
            None,
            Some("u0"),
            Some("u1"),
            Some("u2"),
            Some("ops"),
            Some("app"),
        ])
    }

    fn org_of(
        teams: [bool; 4],
        agents: &[Option<&'static str>],
        named: &[(String, &str)],
    ) -> OrgDefinition {
        let pairs: Vec<(&str, &str)> = named
            .iter()
            .map(|(name, one)| (name.as_str(), *one))
            .collect();
        let mut org = naming("bob", &pairs);
        org.units[0].parent = Some(id("u2"));
        let parents = [None, Some("u0"), Some("u1"), None];
        for (at, unit) in ABOVE.iter().chain(["ops"].iter()).enumerate() {
            let one = OrgUnit::new(id(unit), *unit).with_parent(parents[at].map(id));
            let one = if teams[at] {
                one.with_team("https://two.example.com")
            } else {
                one
            };
            org.units.push(one);
        }
        org.agents = AGENTS
            .iter()
            .zip(agents)
            .map(|(agent, unit)| Agent::new(id(agent), *agent, unit.map(id)))
            .collect();
        org
    }

    fn is_in_reach(teams: [bool; 4], unit: Option<&str>) -> bool {
        match unit {
            None | Some("app") => true,
            Some("ops") => false,
            Some(above) => !teams[ABOVE.iter().position(|one| *one == above).unwrap()],
        }
    }

    fn may_be(teams: [bool; 4], agents: &[Option<&str>], one: &str) -> bool {
        match AGENTS.iter().position(|agent| *agent == one) {
            Some(at) => is_in_reach(teams, agents[at]),
            None => ["alice", "bob", "finance", "counsel"].contains(&one),
        }
    }

    proptest! {
        #[test]
        fn participants_are_taken_exactly_when_each_is_within_reach_and_named_once(
            teams in prop::array::uniform4(any::<bool>()),
            agents in prop::collection::vec(unit_choice(), 4),
            ids in prop::collection::vec(prop::sample::select(POOL.to_vec()), 0..5),
        ) {
            let named: Vec<(String, &str)> =
                ids.iter().enumerate().map(|(at, one)| (format!("p{at}"), *one)).collect();
            let org = org_of(teams, &agents, &named);
            let distinct = ids.iter().collect::<std::collections::BTreeSet<_>>().len() == ids.len();
            let expected = distinct && ids.iter().all(|one| may_be(teams, &agents, one));
            prop_assert_eq!(org.validate_any_shape().is_ok(), expected, "{:?}", org.validate_any_shape());
        }
    }
}
