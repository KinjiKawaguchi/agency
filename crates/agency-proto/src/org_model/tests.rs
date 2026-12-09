use crate::keys::AccountKey;
use crate::org::{Department, OrgDefinition, Person, Root, TeamPlace};
use crate::Id;

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn person(name: &str, seed: u8, department: Option<&str>) -> Person {
    let key = AccountKey::from_seed([seed; 32]).public();
    Person::new(id(name), name, id(name), key).with_department(department.map(id))
}

fn department(name: &str, parent: Option<&str>, head: Option<&str>) -> Department {
    Department {
        id: id(name),
        label: name.into(),
        parent: parent.map(id),
        head: head.map(id),
    }
}

/// acme: alice is the root; `product` (headed by alice) holds `dev` (headed by bob) and `ops` (no head); carol is in
/// `dev`, dave in `ops`, bob in `dev`; the team `app` is in `dev`, `web` in no department.
fn acme() -> OrgDefinition {
    let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
    OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        root,
        "2026-11-28T00:00:00Z".into(),
    )
    .with_departments(vec![
        department("product", None, Some("alice")),
        department("dev", Some("product"), Some("bob")),
        department("ops", Some("product"), None),
    ])
    .with_people(vec![
        person("alice", 1, Some("product")),
        person("bob", 2, Some("dev")),
        person("carol", 3, Some("dev")),
        person("dave", 4, Some("ops")),
    ])
    .with_teams(vec![
        TeamPlace::new(id("app"), "App", "https://one.example.com")
            .with_department(Some(id("dev"))),
        TeamPlace::new(id("web"), "Web", "https://two.example.com"),
    ])
}

#[test]
fn the_teams_are_the_definitions_places_in_its_order() {
    let org = acme();
    let teams: Vec<(Id, String, Option<Id>)> = org
        .teams()
        .map(|team| (team.id, team.node, team.department))
        .collect();
    assert_eq!(
        teams,
        [
            (
                id("app"),
                "https://one.example.com".to_owned(),
                Some(id("dev"))
            ),
            (id("web"), "https://two.example.com".to_owned(), None),
        ]
    );
    assert_eq!(org.team(&id("web")).unwrap().label, "Web");
    assert!(org.team(&id("dev")).is_none(), "a department is not a team");
}

#[test]
fn the_units_are_the_departments_then_the_teams_and_only_the_departments_hold_others() {
    let org = acme();
    let units: Vec<(Id, Option<Id>, bool)> = org
        .units()
        .map(|unit| (unit.id, unit.parent, unit.team.is_some()))
        .collect();
    assert_eq!(
        units,
        [
            (id("product"), None, false),
            (id("dev"), Some(id("product")), false),
            (id("ops"), Some(id("product")), false),
            (id("app"), Some(id("dev")), true),
            (id("web"), None, true),
        ]
    );
    assert_eq!(org.group(&id("dev")).unwrap().head, Some(id("bob")));
    assert!(org.group(&id("app")).is_none(), "a team holds no unit");
}

#[test]
fn a_department_and_a_team_may_share_an_id_and_a_parent_is_the_department() {
    let org = acme().with_teams(vec![TeamPlace::new(
        id("dev"),
        "Dev team",
        "https://one.example.com",
    )]);
    assert_eq!(org.units().filter(|unit| unit.id == id("dev")).count(), 2);
    assert_eq!(org.group(&id("dev")).unwrap().label, "dev");
    assert_eq!(org.team(&id("dev")).unwrap().label, "Dev team");
}

#[test]
fn the_org_is_headed_by_the_root_s_person_or_by_no_one() {
    assert_eq!(acme().head(), Some(&id("alice")));
    let without = acme().with_people(vec![person("bob", 2, None)]);
    assert_eq!(
        without.head(),
        None,
        "the root's account is no person of the org"
    );
}

#[test]
fn a_person_reports_to_the_head_of_the_unit_it_is_in_and_a_head_to_the_head_above() {
    let org = acme();
    let reports = |name: &str| org.reports_to(&id(name));
    assert_eq!(reports("carol"), Some(id("bob")), "dev's head");
    assert_eq!(
        reports("bob"),
        Some(id("alice")),
        "dev's head reports to product's"
    );
    assert_eq!(
        reports("dave"),
        Some(id("alice")),
        "ops has no head: the head above it"
    );
    assert_eq!(reports("alice"), None, "the org's head reports to no one");
    assert_eq!(reports("mallory"), None, "no such person");

    let loose = org
        .clone()
        .with_people(vec![person("alice", 1, None), person("erin", 5, None)]);
    assert_eq!(
        loose.reports_to(&id("erin")),
        Some(id("alice")),
        "a person in no unit reports to the org's head"
    );
}

#[test]
fn the_org_s_head_is_found_by_the_root_s_account_not_by_a_person_s_id() {
    let mut org = acme();
    let key = AccountKey::from_seed([1; 32]).public();
    let root_person =
        Person::new(id("alice-p"), "Alice", id("alice"), key).with_department(Some(id("product")));
    org = org.with_people(vec![root_person, person("bob", 2, Some("dev"))]);
    assert_eq!(
        org.head(),
        Some(&id("alice-p")),
        "the person whose account is the root's"
    );
}

#[test]
fn a_report_walks_up_every_level_to_the_nearest_head() {
    let mut org = acme();
    org.departments_mut()[0].head = Some(id("erin"));
    let mut people = org.people.clone();
    people.push(person("erin", 5, Some("product")));
    let org = org.with_people(people);
    let reports = |name: &str| org.reports_to(&id(name));
    assert_eq!(reports("carol"), Some(id("bob")), "dev's head");
    assert_eq!(
        reports("bob"),
        Some(id("erin")),
        "dev's head reports to product's head"
    );
    assert_eq!(
        reports("dave"),
        Some(id("erin")),
        "ops has none: the head above it"
    );
    assert_eq!(
        reports("erin"),
        Some(id("alice")),
        "product's head reports to the org's head"
    );
    assert_eq!(reports("alice"), None);
}

fn in_units() -> OrgDefinition {
    crate::org_units::lift(&acme()).unwrap()
}

#[test]
fn writing_a_department_or_a_team_changes_the_unit_in_place_and_keeps_what_it_does_not_carry() {
    let mut org = in_units();
    let head =
        |org: &OrgDefinition, unit: &str| org.units().find(|one| one.id == id(unit)).unwrap().head;
    // A team's head is the unit's, not the team's: a change of the team leaves it.
    org.units_mut()
        .iter_mut()
        .find(|one| one.id == id("app"))
        .unwrap()
        .head = Some(id("carol"));
    let app = org.team(&id("app")).unwrap().with_label("Application");
    org.put_team(app).unwrap();
    assert_eq!(head(&org, "app"), Some(id("carol")));
    assert_eq!(org.team(&id("app")).unwrap().label, "Application");
    let ops = Department {
        label: "Operations".into(),
        ..org.group(&id("ops")).unwrap()
    };
    org.put_group(ops).unwrap();
    assert_eq!(org.group(&id("ops")).unwrap().label, "Operations");
    assert_eq!(org.units().count(), 5, "written in place, not added");
}

#[test]
fn in_units_a_team_is_not_written_as_a_department_nor_a_department_as_a_team() {
    let mut org = in_units();
    let as_group = Department {
        id: id("app"),
        label: "App".into(),
        parent: None,
        head: None,
    };
    let said = org.put_group(as_group).unwrap_err();
    assert!(said.contains("app is a team"), "{said}");
    let as_team = TeamPlace::new(id("ops"), "Ops", "https://x.example.com");
    let said = org.put_team(as_team).unwrap_err();
    assert!(said.contains("ops is a department"), "{said}");
    assert!(org.team(&id("app")).is_some() && org.team(&id("ops")).is_none());
}

#[test]
fn with_departments_a_department_and_a_team_of_one_id_are_written_each_in_its_own_list() {
    let mut org = acme();
    org.put_group(department("web", None, None)).unwrap();
    org.put_team(TeamPlace::new(
        id("web"),
        "Web again",
        "https://two.example.com",
    ))
    .unwrap();
    assert!(org.group(&id("web")).is_some());
    assert_eq!(org.team(&id("web")).unwrap().label, "Web again");
}

/// `in_units()` with who sits where changed: carol in the team `app`, dave in no unit, erin (a node account that
/// only hosts teams) in the team `web`, a helper agent in `app` and another in the department `ops`.
fn staffed() -> OrgDefinition {
    let mut org = in_units();
    let mut place = |name: &str, unit: Option<&str>| {
        let at = org
            .people
            .iter()
            .position(|one| one.id == id(name))
            .unwrap();
        org.people[at].unit = unit.map(id);
    };
    place("carol", Some("app"));
    place("dave", None);
    let mut node = person("erin", 5, None);
    node.unit = Some(id("web"));
    node.kind = Some(crate::org_units::MemberKind::Node);
    org.people.push(node);
    org.with_agents(vec![
        crate::org_units::Agent::new(id("helper"), "Helper", Some(id("app"))),
        crate::org_units::Agent::new(id("planner"), "Planner", Some(id("ops"))),
    ])
}

#[test]
fn a_person_s_team_is_the_nearest_unit_at_or_above_theirs_that_has_one() {
    let org = staffed();
    assert_eq!(org.team_of(&id("carol")), Some(id("app")), "in the team");
    assert_eq!(
        org.team_of(&id("bob")),
        None,
        "in a department with no team"
    );
    assert_eq!(
        org.team_of(&id("alice")),
        None,
        "in a department above teams"
    );
    assert_eq!(org.team_of(&id("dave")), None, "in no unit");
    assert_eq!(org.team_of(&id("nobody")), None, "no one of the org");
    // A unit under a team is in that team.
    let mut deeper = org;
    deeper.units_mut().push(
        crate::org_units::OrgUnit::new(id("app-ios"), "App iOS").with_parent(Some(id("app"))),
    );
    let at = deeper
        .people
        .iter()
        .position(|one| one.id == id("bob"))
        .unwrap();
    deeper.people[at].unit = Some(id("app-ios"));
    assert_eq!(deeper.team_of(&id("bob")), Some(id("app")));
}

#[test]
fn an_agent_s_team_is_the_nearest_unit_at_or_above_its_own_that_has_one_and_a_node_account_has_none(
) {
    let org = staffed();
    assert_eq!(org.team_of(&id("helper")), Some(id("app")));
    assert_eq!(
        org.team_of(&id("planner")),
        None,
        "an agent in a department above teams is in no team"
    );
    assert_eq!(
        org.team_of(&id("erin")),
        None,
        "an account that only hosts teams is no one's member"
    );
    assert_eq!(
        acme().team_of(&id("carol")),
        None,
        "an org written with departments has people in departments only"
    );
}

#[test]
fn an_agent_in_a_unit_under_a_team_is_in_that_team_and_never_in_one_above_a_team_of_its_own() {
    use crate::org_units::{Agent, OrgUnit};
    let mut org = staffed();
    // app > app-ios > app-ios-ui (no teams below app); web is a team with web-sdk, which has a team of its own, below it.
    org.units_mut().extend([
        OrgUnit::new(id("app-ios"), "App iOS").with_parent(Some(id("app"))),
        OrgUnit::new(id("app-ios-ui"), "App iOS UI").with_parent(Some(id("app-ios"))),
        OrgUnit::new(id("web-sdk"), "Web SDK")
            .with_parent(Some(id("web")))
            .with_team("https://sdk.example.com"),
        OrgUnit::new(id("web-sdk-docs"), "Web SDK docs").with_parent(Some(id("web-sdk"))),
    ]);
    let agents = org.agents().to_vec();
    let org = org.with_agents(
        agents
            .into_iter()
            .chain([
                Agent::new(id("ios-bot"), "iOS bot", Some(id("app-ios"))),
                Agent::new(id("ui-bot"), "UI bot", Some(id("app-ios-ui"))),
                Agent::new(id("sdk-bot"), "SDK bot", Some(id("web-sdk"))),
                Agent::new(id("docs-bot"), "Docs bot", Some(id("web-sdk-docs"))),
                Agent::new(id("lost-bot"), "Lost bot", Some(id("no-such-unit"))),
                Agent::new(id("loose-bot"), "Loose bot", None),
            ])
            .collect(),
    );
    assert_eq!(
        org.team_of(&id("ios-bot")),
        Some(id("app")),
        "one level under a team"
    );
    assert_eq!(
        org.team_of(&id("ui-bot")),
        Some(id("app")),
        "two levels under a team"
    );
    assert_eq!(
        org.team_of(&id("sdk-bot")),
        Some(id("web-sdk")),
        "its own team's unit"
    );
    assert_eq!(
        org.team_of(&id("docs-bot")),
        Some(id("web-sdk")),
        "under the sub-unit that has its own team, not under web above it"
    );
    assert_eq!(
        org.team_of(&id("lost-bot")),
        None,
        "a unit the definition does not hold"
    );
    assert_eq!(org.team_of(&id("loose-bot")), None, "no unit");
}
