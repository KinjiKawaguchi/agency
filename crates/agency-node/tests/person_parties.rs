//! A person of the org says which participant of a team they are (`personParties`), so that a client can put the state
//! the view gives that participant on the person's place on the org screen (agency#1585). The join is on the org
//! id the node owns, never on a name or a label; for a team elsewhere the home node keeps only the persons its own
//! definition puts in that team, and a person it cannot place is unknown, never idle.
mod common;

use agency_core::invites::{invite, join};
use agency_core::read_auth::sign_read;
use agency_core::views::refresh;
use agency_proto::org::Role;
use common::talk::{agent, in_units, ready, remote, with_people};
use common::{body, get, id, joined_bob, memory_runtime, node, put_org_in_units, Running, TOKEN};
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
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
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
        .unwrap()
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
    let mut theirs = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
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
        .unwrap()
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

/// The team's own node's answer to the signed read of `reader`, as JSON.
async fn fed_view(alice: &Running, reader: &Running, who: &str) -> Value {
    let path = "/fed/v1/teams/acme/app/view";
    let auth = sign_read(reader.node.key(), &id(who), "GET", path, reader.node.now());
    let mut request = reqwest::Client::new().get(format!("{}{path}", alice.url()));
    for (name, value) in agency_adapters::peers::read_headers(&auth) {
        request = request.header(name, value);
    }
    request.send().await.unwrap().json().await.unwrap()
}

#[tokio::test]
async fn a_team_names_its_people_to_a_member_and_not_to_a_guest_that_only_answers() {
    let (alice, memory, _) = ready().await;
    let bob = joined_bob(&alice).await;
    let link = invite(&alice.node, &id("acme"), None, Role::Answerer).unwrap();
    let cara = node("cara", memory_runtime().0).await;
    join(&cara.node, &link, |_| true).await.unwrap();
    memory.lock().unwrap().people = vec![agent("lead"), agent("dev")];
    staffed(
        &alice,
        &[("alice", "product"), ("bob", "app"), ("cara", "app")],
    );
    with_people(&alice, "app", &[("dev", "bob")]);
    let as_member = fed_view(&alice, &bob, "bob").await;
    assert_eq!(
        as_member["personParties"],
        json!([{ "name": "dev", "id": "bob" }]),
        "{as_member}"
    );
    let as_answerer = fed_view(&alice, &cara, "cara").await;
    assert!(as_answerer.get("view").is_some(), "{as_answerer}");
    assert!(
        as_answerer.get("personParties").is_none(),
        "a guest's view is cut to what it answers: {as_answerer}"
    );
}

/// A team's node that answers every request with `body`, as JSON.
async fn answering(body: String) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let body = body.clone();
            tokio::spawn(async move {
                let mut buffer = vec![0u8; 1 << 16];
                let _ = socket.read(&mut buffer).await;
                let head = format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(body.as_bytes()).await;
            });
        }
    });
    origin
}

#[tokio::test]
async fn a_view_answer_naming_more_than_two_hundred_person_parties_is_not_kept() {
    let (alice, _, _) = ready().await;
    let mut view: Value =
        serde_json::from_str(include_str!("../../../testdata/teamview.sample.json")).unwrap();
    view["team"] = json!("web");
    let parties: Vec<Value> = (0..201)
        .map(|n| json!({ "name": format!("p{n}"), "id": "bob" }))
        .collect();
    let answer = json!({ "view": view, "personParties": parties });
    let node = answering(answer.to_string()).await;
    common::talk::place_web_at(&alice, &node);
    refresh(&alice.node).await.unwrap();
    let replica = alice
        .node
        .store()
        .load_replica(&id("acme"), &id("web"))
        .unwrap()
        .unwrap();
    assert!(
        replica.view.is_none() && replica.error.is_some(),
        "{replica:?}"
    );
    assert!(replica.person_parties.is_empty());
}

#[tokio::test]
async fn a_team_names_at_most_two_hundred_people_the_first_by_name_so_its_answer_is_never_dropped()
{
    let (alice, _, _) = ready().await;
    let people: Vec<Value> = (0..250)
        .map(|n| json!({ "id": format!("p-{n:03}"), "label": "P", "unit": "app" }))
        .collect();
    staffed(&alice, &[("alice", "product")]);
    let mut doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let mut body = serde_json::to_value(&doc.body).unwrap();
    for person in &people {
        let mut more = alice_like(&body);
        more["id"] = person["id"].clone();
        more["unit"] = json!("app");
        body["people"].as_array_mut().unwrap().push(more);
    }
    doc.body = serde_json::from_value(body).unwrap();
    alice.replace_kept_version(&doc);
    let names: Vec<(String, String)> = (0..250)
        .map(|n| (format!("n{n:03}"), format!("p-{n:03}")))
        .collect();
    let pairs: Vec<(&str, &str)> = names
        .iter()
        .map(|(name, who)| (name.as_str(), who.as_str()))
        .collect();
    with_people(&alice, "app", &pairs);
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let hosted = alice.node.hosted(&id("acme"), &id("app")).unwrap();
    let parties = agency_core::views::person_parties(&doc.body, &hosted);
    assert_eq!(parties.len(), 200);
    assert_eq!(
        (parties[0].name.as_str(), parties[199].name.as_str()),
        ("n000", "n199")
    );
}

/// A person entry of the definition's JSON to copy: alice's, with her own key and account.
fn alice_like(body: &Value) -> Value {
    body["people"][0].clone()
}

#[tokio::test]
async fn a_participant_called_owner_that_the_map_gives_to_someone_else_is_not_also_the_team_s_owner(
) {
    let (alice, memory, _) = ready().await;
    let _bob = joined_bob(&alice).await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("owner")];
    staffed(&alice, &[("alice", "app"), ("bob", "app")]);
    // Alice owns the team, and its map says the participant `owner` is bob.
    with_people(&alice, "app", &[("owner", "bob")]);
    let said = snapshot(&alice, "app").await;
    assert_eq!(
        said["personParties"],
        json!([{ "name": "owner", "id": "bob" }]),
        "one participant, one person: {said}"
    );
}
