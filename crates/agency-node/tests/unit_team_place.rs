//! A unit that becomes a team later, or stops being one (agency#1168): `unit-set --node` / `--no-node` and the
//! `node` of `org-apply`, each one version on the root key's node. A team already on a node moves with `team-move`,
//! a team with a plan keeps its place until the plan is cleared, and a node then serves the unit it hosts.
mod common;

use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::reorganize::{self, Reorganization};
use agency_core::units::{self, UnitChange};
use agency_core::{departments, Error, ErrorKind};
use agency_proto::org::{Allocation, SignedOrg, TeamPlan};
use agency_proto::org_units::OrgUnit;
use agency_proto::Id;
use common::{alice, id, joined_bob, Running};

fn acme() -> Id {
    id("acme")
}

fn current(alice: &Running) -> SignedOrg {
    alice.node.store().load_org(&acme()).unwrap()
}

fn refused(result: Result<SignedOrg, Error>, kind: ErrorKind) -> String {
    let error = result.expect_err("refused");
    assert_eq!(error.kind, kind, "{}", error.message);
    error.message
}

fn placed_on(team: Option<Option<&str>>) -> UnitChange {
    UnitChange {
        team: team.map(|at| at.map(str::to_owned)),
        ..UnitChange::default()
    }
}

/// alice's org in units, with the team `app` on her node and the unit `studio`, which no harness runs.
async fn with_studio() -> Running {
    let (alice, _) = alice().await;
    units::org_shape(&alice.node, &acme()).unwrap();
    units::add(&alice.node, &acme(), OrgUnit::new(id("studio"), "Studio")).unwrap();
    alice
}

fn node_of(doc: &SignedOrg, unit: &str) -> Option<String> {
    doc.body
        .units()
        .find(|one| one.id == id(unit))
        .and_then(|one| one.team.as_ref().map(|team| team.node.clone()))
}

#[tokio::test]
async fn a_unit_becomes_a_team_on_a_node_read_first_and_stops_being_one_in_one_version_each() {
    let alice = with_studio().await;
    let bob = joined_bob(&alice).await;
    let before = current(&alice).body.version;
    let said = refused(
        units::change(
            &alice.node,
            &acme(),
            &id("studio"),
            placed_on(Some(Some(&bob.url()))),
        ),
        ErrorKind::Conflict,
    );
    assert!(
        said.contains("has not been read yet"),
        "the root checks a node it names: {said}"
    );
    assert_eq!(current(&alice).body.version, before, "nothing was signed");

    agency_core::peer_about::read_origin(&alice.node, &acme(), &bob.url())
        .await
        .unwrap();
    let doc = units::change(
        &alice.node,
        &acme(),
        &id("studio"),
        placed_on(Some(Some(&bob.url()))),
    )
    .unwrap();
    assert_eq!(doc.body.version, before + 1);
    assert_eq!(node_of(&doc, "studio"), Some(bob.url()));
    let team = doc
        .body
        .team(&id("studio"))
        .expect("the org lists it as a team");
    assert_eq!(team.label, "Studio");

    let doc = units::change(&alice.node, &acme(), &id("studio"), placed_on(Some(None))).unwrap();
    assert_eq!(doc.body.version, before + 2);
    assert_eq!(node_of(&doc, "studio"), None);
    assert!(doc.body.team(&id("studio")).is_none(), "no longer a team");
    assert!(
        doc.body.units().any(|one| one.id == id("studio")),
        "the unit stays"
    );
}

#[tokio::test]
async fn a_team_on_a_node_moves_with_team_move_and_a_malformed_node_is_refused() {
    let alice = with_studio().await;
    let before = current(&alice).body.version;
    let said = refused(
        units::change(
            &alice.node,
            &acme(),
            &id("app"),
            placed_on(Some(Some("https://elsewhere.example"))),
        ),
        ErrorKind::Conflict,
    );
    assert!(said.contains("team-move"), "{said}");
    for malformed in [
        "ftp://studio.example",
        "https://studio.example/path",
        "studio",
    ] {
        refused(
            units::change(
                &alice.node,
                &acme(),
                &id("studio"),
                placed_on(Some(Some(malformed))),
            ),
            ErrorKind::BadRequest,
        );
    }
    assert_eq!(current(&alice).body.version, before, "nothing was signed");
    let same = units::change(
        &alice.node,
        &acme(),
        &id("app"),
        placed_on(Some(Some(&alice.url()))),
    )
    .unwrap();
    assert_eq!(
        node_of(&same, "app"),
        Some(alice.url()),
        "its own node again changes nothing"
    );
}

#[tokio::test]
async fn a_team_with_a_plan_keeps_its_place_until_the_plan_is_cleared() {
    let alice = with_studio().await;
    let plan = TeamPlan::new(
        Allocation {
            new_feature: 40,
            improvement: 20,
            maintenance: 20,
            debt: 10,
            incident: 10,
        },
        100,
    );
    departments::plan_team(&alice.node, &acme(), &id("app"), Some(plan)).unwrap();
    let before = current(&alice).body.version;
    let said = refused(
        units::change(&alice.node, &acme(), &id("app"), placed_on(Some(None))),
        ErrorKind::Conflict,
    );
    assert!(
        said.contains("team-plan --org acme --team app --none"),
        "{said}"
    );
    assert_eq!(current(&alice).body.version, before, "nothing was signed");
    departments::plan_team(&alice.node, &acme(), &id("app"), None).unwrap();
    let doc = units::change(&alice.node, &acme(), &id("app"), placed_on(Some(None))).unwrap();
    assert_eq!(node_of(&doc, "app"), None);
}

#[tokio::test]
async fn org_apply_places_a_new_unit_and_takes_a_team_away_in_one_version() {
    let alice = with_studio().await;
    let before = current(&alice).body.version;
    let here = alice.url();
    let change: Reorganization = serde_json::from_value(serde_json::json!({"units": [
        {"id": "lab", "label": "Lab", "node": here},
        {"id": "studio", "node": here},
        {"id": "app", "node": null}
    ]}))
    .unwrap();
    let doc = reorganize::reorganize(&alice.node, &acme(), &change).unwrap();
    assert_eq!(doc.body.version, before + 1);
    assert_eq!(node_of(&doc, "lab"), Some(here.clone()));
    assert_eq!(node_of(&doc, "studio"), Some(here));
    assert_eq!(node_of(&doc, "app"), None);

    let moving: Reorganization =
        serde_json::from_str(r#"{"units": [{"id": "lab", "node": "https://other.example"}]}"#)
            .unwrap();
    let said = refused(
        reorganize::reorganize(&alice.node, &acme(), &moving),
        ErrorKind::Conflict,
    );
    assert!(
        said.contains("unit lab") && said.contains("team-move"),
        "{said}"
    );
    assert_eq!(
        current(&alice).body.version,
        before + 1,
        "nothing was signed"
    );
}

#[tokio::test]
async fn the_node_serves_a_unit_once_it_is_a_team_here_and_its_request_reaches_the_owner() {
    let alice = with_studio().await;
    alice
        .node
        .update_config(|config| {
            let runtime = RuntimeCommand::of(vec!["/nonexistent".into()]);
            config
                .teams
                .push(HostedTeam::new(acme(), id("studio"), id("alice"), runtime));
        })
        .unwrap();
    let view = format!("{}/api/orgs/acme/teams/studio/view", alice.url());
    assert!(
        alice.node.hosted(&acme(), &id("studio")).is_none(),
        "the org does not list it, so it is not served"
    );
    let answer = reqwest::get(&view).await.unwrap();
    assert!(!answer.status().is_success(), "{}", answer.status());

    units::change(
        &alice.node,
        &acme(),
        &id("studio"),
        placed_on(Some(Some(&alice.url()))),
    )
    .unwrap();
    assert!(alice.node.hosted(&acme(), &id("studio")).is_some());
    let answer = reqwest::get(&view).await.unwrap();
    assert!(answer.status().is_success(), "{}", answer.status());
    let body = answer.text().await.unwrap();
    assert!(
        body.contains("Make a key?"),
        "the team's request reaches the owner: {body}"
    );
}
