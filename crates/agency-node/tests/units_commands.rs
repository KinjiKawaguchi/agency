//! Moving an org to units and the commands of an org in units (agency#674): the move is one version and is
//! refused with its reason, the department and team commands work on both shapes, and the units, agents and heads
//! have commands that refuse an org that is not in units and say how to move it.
mod common;

use agency_core::units::{AgentChange, UnitChange};
use agency_core::{departments, kpis, orgs, teams, units, Error, ErrorKind};
use agency_proto::org::{Department, SignedOrg, TeamPlace};
use agency_proto::org_units::{Agent, OrgUnit};
use agency_proto::outcome::{Currency, GoodWhen, Kpi, KpiKind, KpiUnit};
use agency_proto::Id;
use common::{alice, id, Running};

fn acme() -> Id {
    id("acme")
}

fn current(alice: &Running) -> SignedOrg {
    alice.node.store().load_org(&acme()).unwrap().unwrap()
}

fn refused(result: Result<SignedOrg, Error>, kind: ErrorKind) -> String {
    let error = result.expect_err("refused");
    assert_eq!(error.kind, kind, "{}", error.message);
    error.message
}

/// alice's org, written in units: the team `app`, which runs on this node, and nothing else.
async fn in_units() -> Running {
    let (alice, _) = alice().await;
    units::org_shape(&alice.node, &acme()).unwrap();
    alice
}

#[tokio::test]
async fn the_move_is_one_version_that_is_the_lift_of_the_one_before_and_happens_once() {
    let (alice, _) = alice().await;
    let before = current(&alice).body;
    let moved = units::org_shape(&alice.node, &acme()).unwrap().body;
    assert!(moved.is_in_units());
    assert_eq!(moved.version, before.version + 1);
    let ids: Vec<String> = moved.units().map(|one| one.id.to_string()).collect();
    assert_eq!(ids, ["app"], "the team keeps its id through the move");
    let said = refused(units::org_shape(&alice.node, &acme()), ErrorKind::Conflict);
    assert!(said.contains("in units already"), "{said}");
}

#[tokio::test]
async fn a_department_and_a_team_of_one_id_refuse_the_move_naming_the_pair() {
    let (alice, _) = alice().await;
    let clash = Department {
        id: id("app"),
        label: "App".into(),
        parent: None,
        head: None,
    };
    departments::add(&alice.node, &acme(), clash).unwrap();
    let said = refused(units::org_shape(&alice.node, &acme()), ErrorKind::Conflict);
    assert!(
        said.contains("department app and team app share an id"),
        "{said}"
    );
    assert!(!current(&alice).body.is_in_units(), "nothing was signed");
}

#[tokio::test]
async fn the_commands_of_units_refuse_an_org_with_departments_and_say_how_to_move_it() {
    let (alice, _) = alice().await;
    let said = refused(
        units::add(&alice.node, &acme(), OrgUnit::new(id("studio"), "Studio")),
        ErrorKind::Conflict,
    );
    assert!(said.contains("agency org-shape --org acme"), "{said}");
    let agent = Agent::new(id("planner"), "Planner", None);
    assert!(refused(
        units::add_agent(&alice.node, &acme(), agent),
        ErrorKind::Conflict
    )
    .contains("org-shape"));
    assert!(refused(
        units::set_head(&alice.node, &acme(), Some(id("alice"))),
        ErrorKind::Conflict
    )
    .contains("org-shape"));
}

#[tokio::test]
async fn units_nest_have_heads_and_are_removed_only_when_they_hold_nothing() {
    let alice = in_units().await;
    let node = &alice.node;
    let product = OrgUnit::new(id("product"), "Product").with_head(Some(id("alice")));
    units::add(node, &acme(), product).unwrap();
    let studio = OrgUnit::new(id("studio"), "Studio").with_parent(Some(id("product")));
    units::add(node, &acme(), studio).unwrap();
    let said = refused(
        units::add(node, &acme(), OrgUnit::new(id("studio"), "Again")),
        ErrorKind::Conflict,
    );
    assert!(said.contains("already exists"), "{said}");
    let said = refused(
        units::add(
            node,
            &acme(),
            OrgUnit::new(id("x"), "X").with_head(Some(id("nobody"))),
        ),
        ErrorKind::NotFound,
    );
    assert!(said.contains("no person or agent nobody"), "{said}");
    let said = refused(
        units::remove(node, &acme(), &id("product")),
        ErrorKind::Conflict,
    );
    assert!(said.contains("still holds unit studio"), "{said}");
    let change = UnitChange {
        label: Some("Design".into()),
        head: Some(None),
        parent: Some(None),
        ..UnitChange::default()
    };
    units::change(node, &acme(), &id("studio"), change).unwrap();
    let body = current(&alice).body;
    let studio = body.units().find(|one| one.id == id("studio")).unwrap();
    assert_eq!(
        (studio.label.as_str(), studio.parent.clone()),
        ("Design", None)
    );
    units::remove(node, &acme(), &id("studio")).unwrap();
    assert!(current(&alice)
        .body
        .units()
        .all(|one| one.id != id("studio")));
}

#[tokio::test]
async fn a_unit_too_deep_or_under_itself_is_refused_with_the_limit() {
    let alice = in_units().await;
    let node = &alice.node;
    let mut parent: Option<Id> = None;
    for depth in 1..=15 {
        let unit = OrgUnit::new(id(&format!("u{depth}")), "U").with_parent(parent.clone());
        units::add(node, &acme(), unit).unwrap();
        parent = Some(id(&format!("u{depth}")));
    }
    // `app` is at depth 1 and u1..u15 hold 15 more: one more below u15 is the 16th, and a 17th is too deep.
    units::add(
        node,
        &acme(),
        OrgUnit::new(id("u16"), "U").with_parent(parent.clone()),
    )
    .unwrap();
    let said = refused(
        units::add(
            node,
            &acme(),
            OrgUnit::new(id("u17"), "U").with_parent(Some(id("u16"))),
        ),
        ErrorKind::BadRequest,
    );
    assert!(said.contains("16 units deep"), "{said}");
    let under_itself = UnitChange {
        parent: Some(Some(id("u1"))),
        ..UnitChange::default()
    };
    let said = refused(
        units::change(node, &acme(), &id("u1"), under_itself),
        ErrorKind::NotFound,
    );
    assert!(said.contains("no unit u1"), "{said}");
}

#[tokio::test]
async fn agents_are_added_changed_and_removed_and_one_that_heads_is_kept() {
    let alice = in_units().await;
    let node = &alice.node;
    let planner = Agent::new(id("planner"), "Planner", Some(id("app")));
    units::add_agent(node, &acme(), planner).unwrap();
    let said = refused(
        units::add_agent(node, &acme(), Agent::new(id("alice"), "Alice again", None)),
        ErrorKind::Conflict,
    );
    assert!(said.contains("id of a member"), "{said}");
    let said = refused(
        units::add_agent(node, &acme(), Agent::new(id("x"), "X", Some(id("nowhere")))),
        ErrorKind::NotFound,
    );
    assert!(said.contains("no unit nowhere"), "{said}");
    let change = AgentChange {
        label: Some("Release planner".into()),
        unit: Some(None),
    };
    units::change_agent(node, &acme(), &id("planner"), change).unwrap();
    let body = current(&alice).body;
    assert_eq!(body.agents()[0].label, "Release planner");
    assert_eq!(body.agents()[0].unit, None);
    units::change(
        node,
        &acme(),
        &id("app"),
        UnitChange {
            head: Some(Some(id("planner"))),
            ..UnitChange::default()
        },
    )
    .unwrap();
    let said = refused(
        units::remove_agent(node, &acme(), &id("planner")),
        ErrorKind::Conflict,
    );
    assert!(said.contains("heads unit app"), "{said}");
    units::set_head(node, &acme(), Some(id("planner"))).unwrap();
    assert_eq!(current(&alice).body.head(), Some(&id("planner")));
    units::set_head(node, &acme(), None).unwrap();
    assert_eq!(
        current(&alice).body.head(),
        Some(&id("alice")),
        "the root's person"
    );
    units::change(
        node,
        &acme(),
        &id("app"),
        UnitChange {
            head: Some(None),
            ..UnitChange::default()
        },
    )
    .unwrap();
    units::remove_agent(node, &acme(), &id("planner")).unwrap();
    assert!(current(&alice).body.agents().is_empty());
}

#[tokio::test]
async fn the_department_and_team_commands_work_in_units_and_a_team_goes_under_a_team() {
    let alice = in_units().await;
    let node = &alice.node;
    let ops = Department {
        id: id("ops"),
        label: "Operations".into(),
        parent: None,
        head: Some(id("alice")),
    };
    departments::add(node, &acme(), ops).unwrap();
    let web = TeamPlace::new(id("web"), "Web", alice.url()).with_department(Some(id("app")));
    orgs::add_team(node, &acme(), web).unwrap();
    let body = current(&alice).body;
    assert!(body
        .units()
        .any(|one| one.id == id("ops") && one.team.is_none()));
    let under = body.units().find(|one| one.id == id("web")).unwrap();
    assert_eq!(under.parent, Some(id("app")), "a team under a team");
    assert_eq!(body.teams().count(), 2);
    departments::place_team(node, &acme(), &id("web"), Some(id("ops"))).unwrap();
    teams::set_label(node, &acme(), &id("web"), "Website".into()).unwrap();
    orgs::move_team(node, &acme(), &id("app"), "https://app.example".into()).unwrap();
    let body = current(&alice).body;
    let web = body.team(&id("web")).unwrap();
    assert_eq!(
        (web.label.as_str(), web.department.clone()),
        ("Website", Some(id("ops")))
    );
    assert_eq!(body.team(&id("app")).unwrap().node, "https://app.example");
    let said = refused(
        departments::add(
            node,
            &acme(),
            Department {
                id: id("web"),
                label: "W".into(),
                parent: None,
                head: None,
            },
        ),
        ErrorKind::Conflict,
    );
    assert!(
        said.contains("already exists"),
        "a department and a team share one namespace here: {said}"
    );
    let said = refused(
        units::remove(node, &acme(), &id("ops")),
        ErrorKind::Conflict,
    );
    assert!(said.contains("still holds team web"), "{said}");
    teams::remove(node, &acme(), &id("web")).unwrap();
    departments::remove(node, &acme(), &id("ops")).unwrap();
}

#[tokio::test]
async fn a_plan_and_its_aims_are_kept_in_units_and_a_team_that_runs_here_is_not_removed() {
    let alice = in_units().await;
    let node = &alice.node;
    let revenue = Kpi {
        id: id("revenue"),
        label: "Revenue".into(),
        kind: KpiKind::Business,
        unit: KpiUnit::Money {
            currency: Currency::parse("JPY").unwrap(),
        },
        good_when: GoodWhen::Higher,
        shown_to_teams: false,
    };
    kpis::add(node, &acme(), revenue).unwrap();
    let plan = agency_proto::org::TeamPlan::new(
        agency_proto::org::Allocation {
            new_feature: 40,
            improvement: 20,
            maintenance: 20,
            debt: 10,
            incident: 10,
        },
        100,
    );
    departments::plan_team(node, &acme(), &id("app"), Some(plan)).unwrap();
    kpis::aim(
        node,
        &acme(),
        &id("app"),
        "acme/app#1".into(),
        &id("revenue"),
    )
    .unwrap();
    let body = current(&alice).body;
    let plan = body.team(&id("app")).unwrap().plan.unwrap();
    assert_eq!(plan.aims.len(), 1);
    assert!(body.team(&id("app")).unwrap().plan.is_some());
    kpis::unaim(node, &acme(), &id("app"), "acme/app#1", &id("revenue")).unwrap();
    let said = refused(
        units::remove(node, &acme(), &id("app")),
        ErrorKind::Conflict,
    );
    assert!(said.contains("config.json"), "{said}");
}

#[tokio::test]
async fn a_team_keeps_its_head_when_its_label_plan_or_place_change() {
    let alice = in_units().await;
    let node = &alice.node;
    let head = UnitChange {
        head: Some(Some(id("alice"))),
        ..UnitChange::default()
    };
    units::change(node, &acme(), &id("app"), head).unwrap();
    teams::set_label(node, &acme(), &id("app"), "Application".into()).unwrap();
    orgs::move_team(node, &acme(), &id("app"), "https://app.example".into()).unwrap();
    let body = current(&alice).body;
    let unit = body.units().find(|one| one.id == id("app")).unwrap();
    assert_eq!(
        unit.head,
        Some(id("alice")),
        "the head is the unit's, not the team's"
    );
}

#[tokio::test]
async fn a_teams_people_may_name_an_agent_and_only_a_name_no_one_has_is_unknown() {
    let alice = in_units().await;
    let node = &alice.node;
    units::add_agent(node, &acme(), Agent::new(id("planner"), "Planner", None)).unwrap();
    node.update_config(|config| {
        config.teams[0].people.insert("lead".into(), id("planner"));
        config.teams[0].people.insert("typo".into(), id("ghost"));
    })
    .unwrap();
    let unknown = orgs::unknown_addressees(node).unwrap();
    let named: Vec<&str> = unknown.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(named, ["typo"], "an agent of the org is someone it knows");
}

#[tokio::test]
async fn an_agent_may_not_take_a_name_a_team_runtime_reserves() {
    let alice = in_units().await;
    let said = refused(
        units::add_agent(&alice.node, &acme(), Agent::new(id("owner"), "Owner", None)),
        ErrorKind::BadRequest,
    );
    assert!(said.contains("a name a team runtime reserves"), "{said}");
}

#[tokio::test]
async fn an_agent_may_not_be_given_a_label_that_is_a_members_and_a_rename_is_checked_too() {
    let alice = in_units().await;
    let node = &alice.node;
    let member_label = current(&alice).body.people[0].label.clone();
    let said = refused(
        units::add_agent(
            node,
            &acme(),
            Agent::new(id("planner"), member_label.to_uppercase(), None),
        ),
        ErrorKind::Conflict,
    );
    assert!(said.contains("the label of member alice"), "{said}");
    units::add_agent(node, &acme(), Agent::new(id("planner"), "Planner", None)).unwrap();
    let rename = AgentChange {
        label: Some(format!(" {member_label} ")),
        unit: None,
    };
    let said = refused(
        units::change_agent(node, &acme(), &id("planner"), rename),
        ErrorKind::Conflict,
    );
    assert!(said.contains("the label of member alice"), "{said}");
}
