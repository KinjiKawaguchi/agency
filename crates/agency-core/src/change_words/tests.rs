use super::*;
use agency_proto::history::{ChangeOutcome, NamedId};
use agency_proto::org::Person;
use agency_proto::org::Root;
use agency_proto::{AccountKey, Id};

fn org() -> OrgDefinition {
    let alice = Id::parse("alice").unwrap();
    let root = Root::new(alice, AccountKey::from_seed([1; 32]).public());
    let at = "2026-11-24T12:00:00Z".to_owned();
    OrgDefinition::new(Id::parse("acme").unwrap(), "Acme".into(), root, at)
}

#[test]
fn every_change_says_a_change_no_words_name_and_says_nothing_for_none() {
    // The org's id has no words: no version changes it.
    let before = org();
    let mut after = before.clone();
    after.version = 2;
    after.org = Id::parse("other").unwrap();
    assert_eq!(
        every_change(&before, &after),
        ["change something these words do not name"]
    );
    let mut same = before.clone();
    same.version = 2;
    assert!(every_change(&before, &same).is_empty());
}

#[test]
fn a_change_no_words_name_is_still_said() {
    let before = org();
    let mut after = before.clone();
    after.version = 2;
    after.org = Id::parse("other").unwrap();
    let said = describe(Some(&before), &after);
    assert_eq!(said, "other: change something this prompt does not name");
    let mut same = before.clone();
    same.version = 2;
    let said = describe(Some(&before), &same);
    assert_eq!(
        said,
        "acme: sign the next version, which changes nothing else"
    );
}

fn with_seats(count: usize) -> OrgDefinition {
    let mut before = org();
    before.seats = (0..count)
        .map(|n| {
            agency_proto::seat::Seat::new(
                Id::parse(&format!("seat-{n}")).unwrap(),
                format!("Seat {n}"),
            )
        })
        .collect();
    let bob = AccountKey::from_seed([3; 32]).public();
    before.people.push(Person::new(
        Id::parse("bob").unwrap(),
        "Bob",
        Id::parse("bob").unwrap(),
        bob,
    ));
    before
}

#[test]
fn every_claim_is_named_however_many_other_changes_there_are() {
    let before = with_seats(6);
    let mut after = before.clone();
    after.version = 2;
    let taken: Vec<Id> = before.seats.iter().map(|seat| seat.id.clone()).collect();
    after.seats.clear();
    after.people[0].formerly = taken;
    let said = describe(Some(&before), &after);
    for n in 0..6 {
        assert!(
            said.contains(&format!("bob takes seat seat-{n} (\"Seat {n}\")")),
            "{said}"
        );
    }
    assert!(
        said.contains("and 2 other changes: seat"),
        "the seats gone are counted: {said}"
    );
}

#[test]
fn a_removal_and_a_change_to_a_team_are_named_however_long_the_list_of_changes() {
    let departments = (0..8)
        .map(|n| agency_proto::org::Department {
            id: Id::parse(&format!("u{n}")).unwrap(),
            label: format!("U{n}"),
            parent: None,
            head: None,
        })
        .collect();
    let shape_one =
        org()
            .with_departments(departments)
            .with_teams(vec![agency_proto::org::TeamPlace::new(
                Id::parse("app").unwrap(),
                "App",
                "https://a.example",
            )]);
    let before = agency_proto::org_units::lift(&shape_one).unwrap();
    // Seven changes to departments, which are counted past the fourth, and one more change that is not.
    let seven = |edit: &dyn Fn(&mut OrgDefinition)| {
        let mut after = before.clone();
        after.version = 2;
        for unit in after.units_mut().iter_mut().take(7) {
            unit.label = format!("{} again", unit.label);
        }
        edit(&mut after);
        describe(Some(&before), &after)
    };
    let said = seven(&|_| {});
    assert!(
        said.contains("and 3 other changes: department"),
        "plain changes are counted: {said}"
    );
    let said = seven(&|after| after.units_mut().retain(|unit| unit.id.as_str() != "u7"));
    assert!(
        said.contains("remove department u7"),
        "a removal is named: {said}"
    );
    let said = seven(&|after| after.units_mut()[8].head = Some(Id::parse("alice").unwrap()));
    assert!(
        said.contains("make alice the head of team app"),
        "a change to a team is named: {said}"
    );
}

#[test]
fn a_claim_of_an_id_that_is_no_seat_and_giving_one_up_are_said() {
    let before = with_seats(0);
    let mut after = before.clone();
    after.version = 2;
    after.people[0].formerly = vec![Id::parse("alice").unwrap()];
    let said = describe(Some(&before), &after);
    assert_eq!(said, "acme: bob takes alice, which is no seat");
    let mut later = after.clone();
    later.version = 3;
    later.people[0].formerly.clear();
    assert_eq!(describe(Some(&after), &later), "acme: bob gives up alice");
}

#[test]
fn a_new_member_who_takes_a_seat_is_said_to() {
    let before = with_seats(1);
    let mut after = before.clone();
    after.version = 2;
    after.seats.clear();
    let carol = AccountKey::from_seed([4; 32]).public();
    let person = Person::new(
        Id::parse("carol").unwrap(),
        "Carol",
        Id::parse("carol").unwrap(),
        carol,
    )
    .with_formerly(vec![Id::parse("seat-0").unwrap()]);
    after.people.push(person);
    let said = describe(Some(&before), &after);
    assert!(
        said.contains("carol takes seat seat-0 (\"Seat 0\")"),
        "{said}"
    );
    assert!(said.contains("add member carol (\"Carol\")"), "{said}");
}

/// acme with a department `dev` holding the team `app`, and the root's person in `dev`.
fn with_a_team() -> OrgDefinition {
    use agency_proto::org::{Department, TeamPlace};
    let id = |raw: &str| Id::parse(raw).unwrap();
    let key = AccountKey::from_seed([1; 32]).public();
    let body = org().with_departments(vec![Department {
        id: id("dev"),
        label: "Dev".into(),
        parent: None,
        head: None,
    }]);
    let alice = body.person_in(
        Person::new(id("alice"), "Alice", id("alice"), key),
        Some(id("dev")),
    );
    body.with_people(vec![alice])
        .with_teams(vec![TeamPlace::new(
            id("app"),
            "App",
            "https://one.example.com",
        )
        .with_department(Some(id("dev")))])
}

fn moved(before: &OrgDefinition) -> OrgDefinition {
    let mut after = agency_proto::org_units::lift(before).unwrap();
    after.version = before.version + 1;
    after
}

#[test]
fn the_move_to_units_is_said_once_and_nothing_else_is() {
    let before = with_a_team();
    assert_eq!(
        every_change(&before, &moved(&before)),
        ["move the org to units"]
    );
    assert_eq!(
        describe(Some(&before), &moved(&before)),
        "acme: move the org to units"
    );
}

#[test]
fn what_else_a_move_would_change_is_said_against_the_lift() {
    let before = with_a_team();
    let mut after = moved(&before);
    after.label = "Acme Inc".into();
    assert_eq!(
        every_change(&before, &after),
        [
            "move the org to units",
            "rename the org from \"Acme\" to \"Acme Inc\""
        ]
    );
}

#[test]
fn agents_and_heads_in_units_are_said() {
    use agency_proto::org_units::Agent;
    let id = |raw: &str| Id::parse(raw).unwrap();
    let before = moved(&with_a_team());
    let mut after = before
        .clone()
        .with_agents(vec![Agent::new(id("lead"), "Lead", Some(id("dev")))])
        .with_head(Some(id("lead")));
    after.units_mut()[1].head = Some(id("lead"));
    after.version += 1;
    let said = every_change(&before, &after);
    assert_eq!(
        said,
        [
            "add agent lead (\"Lead\") to unit dev",
            "make lead the head of team app",
            "make lead the org's head"
        ],
        "{said:?}"
    );
    let headed = |about| {
        HistoryChange::new(agency_proto::history::ChangeKind::Changed, about)
            .with_outcome(ChangeOutcome::Head(NamedId::new(
                Id::parse("lead").unwrap(),
                Some("Lead"),
            )))
            .with_says_all(true)
    };
    let fields: Vec<_> = every_change_with_fields(&before, &after)
        .into_iter()
        .map(|(_, fields)| fields)
        .collect();
    assert_eq!(
        fields[1..],
        [
            headed(ChangeSubject::Team).with_id("app").with_name("App"),
            headed(ChangeSubject::Org).with_name("Acme"),
        ]
    );
}

/// A team that goes to a node, or is added on one, is said with its node: a held change tells the owner where the work
/// would run, and a team that stays on its node says nothing of one.
#[test]
fn a_team_placed_on_a_node_names_the_node_and_one_left_where_it_was_does_not() {
    use agency_proto::org_units::OrgUnit;
    let mut before = org();
    before
        .units_mut()
        .push(OrgUnit::new(Id::parse("qa").unwrap(), "QA").with_team("https://one.example"));
    let mut moved = before.clone();
    moved.version = 2;
    moved.units_mut()[0] = moved.units_mut()[0]
        .clone()
        .with_team("https://two.example");
    let said = every_change(&before, &moved);
    assert!(
        said.contains(&"move team qa to the node https://two.example".to_owned()),
        "{said:?}"
    );
    let mut added = before.clone();
    added.version = 2;
    added
        .units_mut()
        .push(OrgUnit::new(Id::parse("ops").unwrap(), "Ops").with_team("https://three.example"));
    let said = every_change(&before, &added);
    assert!(
        said.contains(&"place team ops on the node https://three.example".to_owned()),
        "{said:?}"
    );
    let mut relabelled = before.clone();
    relabelled.version = 2;
    relabelled.units_mut()[0].label = "Quality".into();
    let said = every_change(&before, &relabelled);
    assert!(
        said.iter().all(|line| !line.contains("the node")),
        "a team on the node it had says no node: {said:?}"
    );
}
