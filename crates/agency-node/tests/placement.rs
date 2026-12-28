//! Where a team runs: the org's definition decides (agency#4219), and the node's own configuration gives only how to
//! run it. A place that lags behind this node's URL (the org never placed the team here) is reported, and the team is
//! not served here until `team-move` places it on this node. A team the org moved away from this node is refused with
//! where it went (`team_moved_away.rs`).
mod common;

use agency_core::orgs::{misplaced_teams, move_team, Misplaced};
use agency_core::views::refresh;
use agency_core::ErrorKind;
use common::{alice, alice_placed_elsewhere, body, get, id, joined_bob};

const ELSEWHERE: &str = "http://127.0.0.1:9";

#[tokio::test]
async fn a_team_config_json_names_is_served_only_once_the_definition_places_it_here() {
    let (alice, _memory) = alice_placed_elsewhere(ELSEWHERE).await;
    assert_eq!(
        misplaced_teams(&alice.node).unwrap(),
        vec![Misplaced {
            org: id("acme"),
            team: id("app"),
            place: Some(ELSEWHERE.into()),
        }]
    );
    assert!(
        alice.node.hosted(&id("acme"), &id("app")).is_none(),
        "config.json names it, and the definition places it elsewhere: not served here (agency#4219)"
    );
    alice
        .clock
        .advance(agency_proto::clock::Duration::minutes(1));
    move_team(&alice.node, &id("acme"), &id("app"), alice.url()).unwrap();
    assert!(misplaced_teams(&alice.node).unwrap().is_empty());
    assert!(
        alice.node.hosted(&id("acme"), &id("app")).is_some(),
        "served from that version on, with no restart"
    );
    let snapshot = body(
        get(&alice, "/api/orgs/acme/teams/app/view")
            .send()
            .await
            .unwrap(),
    )
    .await
    .1;
    assert_eq!(snapshot["source"]["kind"], "local");
    refresh(&alice.node).await.unwrap();
    assert!(
        alice
            .node
            .store()
            .load_replica(&id("acme"), &id("app"))
            .unwrap()
            .is_none(),
        "no replica of a team that runs here"
    );
}

#[tokio::test]
async fn team_move_changes_only_that_teams_place_on_the_roots_node() {
    let (alice, _) = alice().await;
    let before = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let moved = move_team(&alice.node, &id("acme"), &id("app"), ELSEWHERE.into()).unwrap();
    assert_eq!(moved.body.version, before.body.version + 1);
    let mut expected: Vec<_> = before.body.teams().collect();
    expected[0].node = ELSEWHERE.into();
    assert_eq!(moved.body.teams().collect::<Vec<_>>(), expected);
    assert_eq!(moved.body.people, before.body.people);

    let refusals = [
        (
            "not an origin",
            "app",
            "https://alice.example/path",
            ErrorKind::BadRequest,
        ),
        ("unknown team", "web", ELSEWHERE, ErrorKind::NotFound),
        ("already there", "app", ELSEWHERE, ErrorKind::Conflict),
    ];
    for (name, team, origin, kind) in refusals {
        let error = move_team(&alice.node, &id("acme"), &id(team), origin.into()).unwrap_err();
        assert_eq!(error.kind, kind, "{name}");
    }
    let bob = joined_bob(&alice).await;
    let error = move_team(&bob.node, &id("acme"), &id("app"), bob.url()).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Forbidden, "only the root's node");

    move_team(&alice.node, &id("acme"), &id("app"), alice.url()).unwrap();
    assert_eq!(misplaced_teams(&alice.node).unwrap(), vec![]);
}
