use super::*;
use crate::config::RuntimeCommand;
use agency_proto::org::{Root, TeamPlace};
use agency_proto::{AccountKey, Id};

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

/// The team acme/app as this node's `config.json` has it: owned by alice, its `reviewer` being carol.
fn configured() -> HostedTeam {
    let runtime = RuntimeCommand::of(vec!["true".into()]);
    HostedTeam::new(id("acme"), id("app"), id("alice"), runtime)
        .with_people(BTreeMap::from([("reviewer".to_owned(), id("carol"))]))
}

fn flat() -> OrgDefinition {
    let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
    OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        root,
        "2026-11-24T12:00:00Z".into(),
    )
    .with_teams(vec![TeamPlace::new(
        id("app"),
        "App",
        "https://one.example.com",
    )])
}

/// acme in units, its team `app` naming `parties` (`None`: naming none).
fn naming(parties: Option<(&str, &[(&str, &str)])>) -> OrgDefinition {
    let mut org = agency_proto::org_units::lift(&flat()).unwrap();
    let parties = parties.map(|(owner, named)| {
        let named = named
            .iter()
            .map(|(name, one)| (id(name), id(one)))
            .collect();
        (id(owner), named)
    });
    let at = org.units().position(|unit| unit.id == id("app")).unwrap();
    org.units_mut()[at] = org.units_mut()[at].clone().with_parties(parties);
    org
}

#[test]
fn a_described_team_takes_its_owner_and_participants_from_the_definition_alone() {
    let definition = naming(Some(("bob", &[("lead", "lead"), ("dana", "dana")])));
    let team = configured().as_defined(Some(&definition));
    assert_eq!(team.owner, id("bob"));
    assert_eq!(
        team.people,
        BTreeMap::from([
            ("dana".to_owned(), id("dana")),
            ("lead".to_owned(), id("lead"))
        ]),
        "carol, whom config.json names, is not read"
    );
    assert_eq!(team.addressee(Some("reviewer")), &id("bob"));
    assert!(configured().is_described(Some(&definition)));
}

#[test]
fn an_owner_with_no_participants_leaves_the_team_none() {
    let definition = naming(Some(("bob", &[])));
    let team = configured().as_defined(Some(&definition));
    assert_eq!(team.owner, id("bob"));
    assert!(team.people.is_empty());
}

#[test]
fn a_team_the_definition_does_not_describe_keeps_the_nodes_own() {
    for definition in [None, Some(naming(None)), Some(flat())] {
        let team = configured().as_defined(definition.as_ref());
        assert_eq!(
            (&team.owner, &team.people),
            (&configured().owner, &configured().people)
        );
        assert!(!configured().is_described(definition.as_ref()));
        assert_eq!(
            configured().parties_line(definition.as_ref()),
            Some(
                "Its owner and participants are read from teams acme/app in config.json: the org's definition does not name them yet"
                    .to_owned()
            )
        );
    }
}

#[test]
fn entries_of_the_node_the_definition_overrides_are_named() {
    let definition = naming(Some(("bob", &[("lead", "lead"), ("reviewer", "carol")])));
    assert_eq!(
        configured().parties_line(Some(&definition)),
        Some(
            "teams acme/app owner and people in config.json are not read: the org's definition names the owner bob and the participants lead=lead, reviewer=carol"
                .to_owned()
        )
    );
    let none = naming(Some(("alice", &[])));
    assert!(configured()
        .parties_line(Some(&none))
        .unwrap()
        .ends_with("the owner alice and the participants none"));
}

#[test]
fn entries_of_the_node_that_agree_are_not_named() {
    let definition = naming(Some(("alice", &[("reviewer", "carol")])));
    assert_eq!(configured().parties_line(Some(&definition)), None);
}
