//! Departments and where teams are, kept in the org's signed definition and changed only by its root.
mod common;

use agency_core::departments::{self, Change};
use agency_core::{orgs, ErrorKind};
use agency_proto::org::{Department, TeamPlace};
use common::{alice, id, joined_bob, Running};

fn department(raw: &str, label: &str, parent: Option<&str>, head: Option<&str>) -> Department {
    Department {
        id: id(raw),
        label: label.into(),
        parent: parent.map(id),
        head: head.map(id),
    }
}

fn body(running: &Running) -> agency_proto::OrgDefinition {
    running
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
}

#[tokio::test]
async fn the_root_builds_departments_and_places_teams_in_them() {
    let (alice, _) = alice().await;
    let org = id("acme");
    let before = body(&alice).version;
    departments::add(
        &alice.node,
        &org,
        department("dev", "Development", None, Some("alice")),
    )
    .unwrap();
    departments::add(
        &alice.node,
        &org,
        department("clients", "Clients", Some("dev"), None),
    )
    .unwrap();
    departments::place_team(&alice.node, &org, &id("app"), Some(id("dev"))).unwrap();
    let web = TeamPlace::new(id("web"), "Web", alice.url()).with_department(Some(id("clients")));
    orgs::add_team(&alice.node, &org, web).unwrap();

    let now = body(&alice);
    assert_eq!(now.version, before + 4, "one signed version per change");
    let departments: Vec<_> = now.groups().collect();
    assert_eq!(departments[0].head, Some(id("alice")));
    assert_eq!(departments[1].parent, Some(id("dev")));
    let team_of = |team: &str| now.team(&id(team)).unwrap().department.clone();
    assert_eq!(
        (team_of("app"), team_of("web")),
        (Some(id("dev")), Some(id("clients")))
    );

    let renamed = Change {
        label: Some("Agency development".into()),
        head: Some(None),
        ..Change::default()
    };
    departments::change(&alice.node, &org, &id("dev"), renamed).unwrap();
    let dev = body(&alice).groups().next().unwrap();
    assert_eq!((dev.label.as_str(), dev.head), ("Agency development", None));

    departments::place_team(&alice.node, &org, &id("app"), None).unwrap();
    assert_eq!(body(&alice).team(&id("app")).unwrap().department, None);
}

#[tokio::test]
async fn departments_stay_a_tree_with_real_links() {
    let (alice, _) = alice().await;
    let org = id("acme");
    departments::add(
        &alice.node,
        &org,
        department("dev", "Development", None, None),
    )
    .unwrap();
    departments::add(
        &alice.node,
        &org,
        department("clients", "Clients", Some("dev"), None),
    )
    .unwrap();
    let version = body(&alice).version;

    let refusals = [
        (
            "a duplicate id",
            departments::add(&alice.node, &org, department("dev", "Again", None, None)),
            ErrorKind::Conflict,
        ),
        (
            "an unknown parent",
            departments::add(
                &alice.node,
                &org,
                department("ops", "Ops", Some("nope"), None),
            ),
            ErrorKind::NotFound,
        ),
        (
            "a head who is not a member",
            departments::add(
                &alice.node,
                &org,
                department("ops", "Ops", None, Some("carol")),
            ),
            ErrorKind::NotFound,
        ),
        (
            "a department under its own child",
            departments::change(
                &alice.node,
                &org,
                &id("dev"),
                Change {
                    parent: Some(Some(id("clients"))),
                    ..Change::default()
                },
            ),
            ErrorKind::BadRequest,
        ),
        (
            "a department under itself",
            departments::change(
                &alice.node,
                &org,
                &id("dev"),
                Change {
                    parent: Some(Some(id("dev"))),
                    ..Change::default()
                },
            ),
            ErrorKind::BadRequest,
        ),
        (
            "removing a department that holds one",
            departments::remove(&alice.node, &org, &id("dev")),
            ErrorKind::Conflict,
        ),
        (
            "a team in an unknown department",
            departments::place_team(&alice.node, &org, &id("app"), Some(id("nope"))),
            ErrorKind::NotFound,
        ),
        (
            "a new team in an unknown department",
            orgs::add_team(
                &alice.node,
                &org,
                TeamPlace::new(id("web"), "Web", alice.url()).with_department(Some(id("nope"))),
            ),
            ErrorKind::NotFound,
        ),
    ];
    for (case, result, kind) in refusals {
        assert_eq!(result.map(|_| ()).unwrap_err().kind, kind, "{case}");
    }
    assert_eq!(body(&alice).version, version, "nothing was signed");

    departments::remove(&alice.node, &org, &id("clients")).unwrap();
    departments::remove(&alice.node, &org, &id("dev")).unwrap();
    assert!(body(&alice).groups().next().is_none());
}

#[tokio::test]
async fn only_the_roots_node_changes_departments() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let refused = departments::add(
        &bob.node,
        &id("acme"),
        department("dev", "Development", None, None),
    )
    .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Forbidden);
}

fn plan(shares: [u32; 5], weekly_budget_usd: u32) -> agency_proto::org::TeamPlan {
    let [new_feature, improvement, maintenance, debt, incident] = shares;
    agency_proto::org::TeamPlan {
        aims: vec![],
        allocation: agency_proto::org::Allocation {
            new_feature,
            improvement,
            maintenance,
            debt,
            incident,
        },
        weekly_budget_usd,
    }
}

#[tokio::test]
async fn the_root_states_a_plan_for_a_team() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    let (org, app) = (id("acme"), id("app"));
    let intended = plan([40, 20, 20, 15, 5], 500);
    departments::plan_team(&alice.node, &org, &app, Some(intended.clone())).unwrap();
    assert_eq!(
        body(&alice).team(&app).unwrap().plan,
        Some(intended.clone())
    );

    let version = body(&alice).version;
    for (case, shares) in [("99", [40, 20, 20, 15, 4]), ("101", [40, 20, 20, 15, 6])] {
        let refused = departments::plan_team(&alice.node, &org, &app, Some(plan(shares, 500)));
        assert_eq!(refused.unwrap_err().kind, ErrorKind::BadRequest, "{case}");
    }
    let unknown = departments::plan_team(&alice.node, &org, &id("nope"), Some(intended.clone()));
    assert_eq!(unknown.unwrap_err().kind, ErrorKind::NotFound);
    let by_member = departments::plan_team(&bob.node, &org, &app, Some(intended));
    assert_eq!(by_member.unwrap_err().kind, ErrorKind::Forbidden);
    assert_eq!(body(&alice).version, version, "nothing was signed");

    departments::plan_team(&alice.node, &org, &app, None).unwrap();
    assert_eq!(body(&alice).team(&app).unwrap().plan, None);
}

#[tokio::test]
async fn a_plan_is_held_to_the_most_a_team_may_state_but_a_version_already_signed_is_not() {
    use agency_proto::org::MAX_WEEKLY_BUDGET_USD;
    let (alice, _) = alice().await;
    let (org, app) = (id("acme"), id("app"));
    let shares = [40, 20, 20, 15, 5];

    let version = body(&alice).version;
    let over = plan(shares, MAX_WEEKLY_BUDGET_USD + 1);
    let refused = departments::plan_team(&alice.node, &org, &app, Some(over)).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::BadRequest);
    assert!(
        refused.to_string().contains("the most a plan states"),
        "{refused}"
    );
    assert_eq!(body(&alice).version, version, "nothing was signed");

    let at_the_most = plan(shares, MAX_WEEKLY_BUDGET_USD);
    departments::plan_team(&alice.node, &org, &app, Some(at_the_most)).unwrap();

    // A version signed by an earlier release may state more, and every node must go on taking it: `validate`
    // has no bound, only the writing command has.
    let huge = plan(shares, u32::MAX);
    agency_core::orgs::amend(&alice.node, &org, |body| {
        body.teams_mut()
            .iter_mut()
            .find(|place| place.id == app)
            .expect("the org has the team")
            .plan = Some(huge.clone());
        Ok(())
    })
    .unwrap();
    assert_eq!(
        body(&alice)
            .team(&app)
            .unwrap()
            .plan
            .unwrap()
            .weekly_budget_usd,
        u32::MAX
    );
}
