//! A person of the org says which participant of a team they are (`personParties`), so that a client can put the state
//! the view gives that participant on the person's place on the org screen (agency#1585). The join is on the org
//! id the node owns, never on a name or a label; for a team elsewhere the home node keeps only the persons its own
//! definition puts in that team, and a person it cannot place is unknown, never idle.
mod common;

use agency_core::views::refresh;
use common::talk::{agent, in_units, ready, remote, with_people};
use common::{body, get, id, joined_bob, put_org_in_units, Running, TOKEN};
use serde_json::{json, Value};

/// A team's snapshot as a member's client reads it (`GET /api/orgs/<org>/teams/<team>/view`).
async fn snapshot(running: &Running, team: &str) -> Value {
    let (status, snapshot) = body(
        get(running, &format!("/api/orgs/acme/teams/{team}/view"))
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, reqwest::StatusCode::OK, "{snapshot}");
    snapshot
}

/// The org in units, `app` on alice's node, with `places` saying where each person sits.
fn staffed(alice: &Running, places: &[(&str, &str)]) {
    in_units(alice, None);
    put_org_in_units(
        alice,
        json!([
            { "id": "product", "label": "Product", "head": "alice" },
            { "id": "app", "label": "App", "parent": "product", "team": { "node": alice.url() } },
        ]),
        json!([{ "id": "app-lead", "label": "App lead", "unit": "app" }]),
        places,
        "product",
    );
}

#[tokio::test]
async fn the_owner_of_a_team_here_is_the_participant_owner_when_the_org_puts_them_in_the_team() {
    let (alice, memory, _) = ready().await;
    memory.lock().unwrap().people = vec![agent("lead")];
    staffed(&alice, &[("alice", "app")]);
    let snapshot = snapshot(&alice, "app").await;
    assert_eq!(
        snapshot["personParties"],
        json!([{ "name": "owner", "id": "alice" }]),
        "{snapshot}"
    );
}

#[tokio::test]
async fn a_person_in_a_department_above_the_team_is_in_no_team_and_so_is_none() {
    let (alice, memory, _) = ready().await;
    memory.lock().unwrap().people = vec![agent("lead")];
    staffed(&alice, &[("alice", "product")]);
    let snapshot = snapshot(&alice, "app").await;
    assert!(
        snapshot.get("personParties").is_none(),
        "left out, not an empty list: {snapshot}"
    );
}

#[tokio::test]
async fn a_named_participant_is_the_person_the_team_s_people_map_says_and_a_name_that_matches_is_not(
) {
    let (alice, memory, _) = ready().await;
    let _bob = joined_bob(&alice).await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("bob"), agent("dev")];
    staffed(&alice, &[("alice", "product"), ("bob", "app")]);
    // `bob` is a participant's name and the person's id and label alike, and the map does not say it is them;
    // `dev` is mapped to bob.
    with_people(&alice, "app", &[("dev", "bob")]);
    let said = snapshot(&alice, "app").await;
    assert_eq!(
        said["personParties"],
        json!([{ "name": "dev", "id": "bob" }]),
        "{said}"
    );
    with_people(&alice, "app", &[]);
    let said = snapshot(&alice, "app").await;
    assert!(
        said.get("personParties").is_none(),
        "a participant named `bob` is not the person bob: {said}"
    );
}

#[tokio::test]
async fn a_person_that_two_participants_of_a_team_here_name_is_said_of_neither() {
    let (alice, memory, _) = ready().await;
    let _bob = joined_bob(&alice).await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("dev"), agent("qa")];
    staffed(&alice, &[("alice", "app"), ("bob", "app")]);
    with_people(&alice, "app", &[("dev", "bob"), ("qa", "bob")]);
    let said = snapshot(&alice, "app").await;
    assert_eq!(
        said["personParties"],
        json!([{ "name": "owner", "id": "alice" }]),
        "bob is named twice, so neither is said; the owner stays: {said}"
    );
}

#[tokio::test]
async fn a_node_account_and_an_agent_are_no_person_parties() {
    let (alice, memory, _) = ready().await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("ci")];
    staffed(&alice, &[("alice", "product")]);
    with_people(&alice, "app", &[("lead", "app-lead"), ("ci", "nobody")]);
    let said = snapshot(&alice, "app").await;
    assert!(said.get("personParties").is_none(), "{said}");
    assert!(
        said["agentParties"].is_array(),
        "the agent is the agents' {said}"
    );
}

/// The org with the team `web` on bob's node, where `places` says who sits where, and the same version on bob's node.
fn staffed_elsewhere(alice: &Running, bob: &Running, places: &[(&str, &str)]) {
    in_units(alice, Some(&bob.url()));
    put_org_in_units(
        alice,
        json!([
            { "id": "product", "label": "Product", "head": "alice" },
            { "id": "app", "label": "App", "parent": "product", "team": { "node": alice.url() } },
            { "id": "web", "label": "Web", "parent": "product", "team": { "node": bob.url() } },
        ]),
        json!([{ "id": "web-lead", "label": "Web lead", "unit": "web" }]),
        places,
        "product",
    );
    let doc = alice.node.store().load_org(&id("acme")).unwrap();
    bob.replace_kept_version(&doc);
}

#[tokio::test]
async fn a_team_node_elsewhere_names_its_people_and_only_those_this_node_puts_in_the_team_are_kept()
{
    let (alice, bob, memory, _) = remote().await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("dev")];
    staffed_elsewhere(&alice, &bob, &[("alice", "product"), ("bob", "web")]);
    // Bob's node names alice (the owner, who sits above the teams) and bob as its participants.
    with_people(&bob, "web", &[("dev", "bob")]);
    refresh(&alice.node).await.unwrap();
    let replica = alice
        .node
        .store()
        .load_replica(&id("acme"), &id("web"))
        .unwrap();
    let named: Vec<&str> = replica
        .person_parties
        .iter()
        .map(|one| one.id.as_str())
        .collect();
    assert_eq!(
        named,
        ["bob"],
        "bob's node names bob; alice is above the teams: {replica:?}"
    );
    let said = snapshot(&alice, "web").await;
    assert_eq!(
        said["personParties"],
        json!([{ "name": "dev", "id": "bob" }]),
        "{said}"
    );
}

#[tokio::test]
async fn a_team_node_that_names_a_person_of_another_team_as_its_own_is_not_believed() {
    let (alice, bob, memory, _) = remote().await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("dev")];
    // This node puts bob in app; bob's node holds a version that moves bob into web and names him there.
    staffed_elsewhere(&alice, &bob, &[("alice", "product"), ("bob", "app")]);
    let mut theirs = alice.node.store().load_org(&id("acme")).unwrap();
    let mut body = serde_json::to_value(&theirs.body).unwrap();
    for person in body["people"].as_array_mut().unwrap() {
        if person["id"] == "bob" {
            person["unit"] = json!("web");
        }
    }
    theirs.body = serde_json::from_value(body).unwrap();
    bob.replace_kept_version(&theirs);
    with_people(&bob, "web", &[("dev", "bob")]);
    refresh(&alice.node).await.unwrap();
    let replica = alice
        .node
        .store()
        .load_replica(&id("acme"), &id("web"))
        .unwrap();
    assert!(
        replica
            .person_parties
            .iter()
            .any(|one| one.id.as_str() == "bob"),
        "bob's node named him: {replica:?}"
    );
    let said = snapshot(&alice, "web").await;
    assert!(
        said.get("personParties").is_none(),
        "bob is app's, whatever web's node says: {said}"
    );
}

#[tokio::test]
async fn a_person_that_a_team_node_elsewhere_names_twice_is_said_of_neither() {
    let (alice, bob, memory, _) = remote().await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("dev"), agent("qa")];
    staffed_elsewhere(&alice, &bob, &[("alice", "product"), ("bob", "web")]);
    with_people(&bob, "web", &[("dev", "bob"), ("qa", "bob")]);
    refresh(&alice.node).await.unwrap();
    let said = snapshot(&alice, "web").await;
    assert!(said.get("personParties").is_none(), "{said}");
}

#[tokio::test]
async fn a_team_node_that_says_none_leaves_its_people_unknown_not_idle() {
    let (alice, bob, memory, _) = remote().await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("dev")];
    staffed_elsewhere(&alice, &bob, &[("alice", "product"), ("bob", "web")]);
    // No people map on bob's node: it names no person (an older node does not send the field either).
    refresh(&alice.node).await.unwrap();
    let said = snapshot(&alice, "web").await;
    assert!(said.get("personParties").is_none(), "{said}");
    assert!(
        said["view"]["people"].is_array(),
        "the view itself is read: {said}"
    );
}
