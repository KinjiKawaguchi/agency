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
    let all: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), "lead")).collect();
    assert!(refusal(&naming("bob", &all)).contains("more than"));
    assert_eq!(
        naming("bob", &all[..MAX_TEAM_PARTICIPANTS]).validate_any_shape(),
        Ok(())
    );
}

#[test]
fn a_unit_with_no_team_takes_no_parties() {
    let unit = OrgUnit::new(id("dev"), "Dev").with_parties(Some((id("bob"), BTreeMap::new())));
    assert_eq!(unit.team, None);
}
