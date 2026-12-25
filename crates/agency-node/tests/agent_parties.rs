//! A talkable agent names the org agent it is (`TalkableAgent.orgAgent`), so that the "Talk to" link on that agent's
//! card on the org chart finds it (agency#968). For a team here the node reads it from the team's `people`; for a team
//! elsewhere the team's node names it (`agentParties`), and the home node keeps only the ids its own definition lists
//! as agents of the org.
mod common;

use agency_core::views::refresh;
use common::talk::{agent, in_units, ready, remote, with_people};
use common::{body, get, id, put_org_in_units, Running, TOKEN};
use serde_json::{json, Value};

async fn agents(running: &Running) -> Vec<Value> {
    let (status, list) = body(
        get(running, "/api/conversations")
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, reqwest::StatusCode::OK, "{list}");
    list["agents"].as_array().unwrap().clone()
}

fn org_agent<'a>(agents: &'a [Value], team: &str, talk_with: &str) -> Option<&'a str> {
    agents
        .iter()
        .find(|agent| agent["team"] == team && agent["talkWith"] == talk_with)
        .unwrap_or_else(|| panic!("no {team}/{talk_with} in {agents:?}"))["orgAgent"]
        .as_str()
}

#[tokio::test]
async fn an_agent_of_a_team_here_names_the_org_agent_it_is_and_a_person_names_none() {
    let (alice, memory, _) = ready().await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("swe-1")];
    in_units(&alice, None);
    with_people(&alice, "app", &[("lead", "app-lead"), ("swe-1", "alice")]);
    let listed = agents(&alice).await;
    assert_eq!(org_agent(&listed, "app", "lead"), Some("app-lead"));
    assert_eq!(
        org_agent(&listed, "app", "swe-1"),
        None,
        "alice is a person, no agent of the org"
    );
}

#[tokio::test]
async fn an_agent_of_a_team_elsewhere_is_named_by_its_node_and_only_as_this_node_s_definition_lists_it(
) {
    let (alice, bob, memory, _) = remote().await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("designer")];
    in_units(&alice, Some(&bob.url()));
    // Bob's node holds a version of the definition that also lists `ghost` as an agent; alice's does not.
    let mut theirs = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let mut listed = theirs.body.agents().to_vec();
    listed.push(agency_proto::org_units::Agent::new(
        id("ghost"),
        "Ghost",
        Some(id("web")),
    ));
    theirs.body = theirs.body.with_agents(listed);
    bob.replace_kept_version(&theirs);
    with_people(&bob, "web", &[("lead", "web-lead"), ("designer", "ghost")]);
    refresh(&alice.node).await.unwrap();
    let replica = alice
        .node
        .store()
        .load_replica(&id("acme"), &id("web"))
        .unwrap()
        .unwrap();
    assert_eq!(
        replica.agent_parties.len(),
        2,
        "bob's node named both: {replica:?}"
    );
    let listed = agents(&alice).await;
    assert_eq!(org_agent(&listed, "web", "lead"), Some("web-lead"));
    assert_eq!(
        org_agent(&listed, "web", "designer"),
        None,
        "never on the team node's word"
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
async fn a_view_answer_naming_more_than_two_hundred_agent_parties_is_not_kept() {
    let (alice, _, _) = ready().await;
    let mut view: Value =
        serde_json::from_str(include_str!("../../../testdata/teamview.sample.json")).unwrap();
    view["team"] = json!("web");
    let parties: Vec<Value> = (0..201)
        .map(|n| json!({ "name": format!("a{n}"), "id": "web-lead" }))
        .collect();
    let answer = json!({ "view": view, "mayMessage": true, "takesCustody": ["hardware"], "agentParties": parties });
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
    assert!(replica.agent_parties.is_empty());
}

#[tokio::test]
async fn a_team_node_that_names_another_team_s_agent_as_its_own_is_not_believed() {
    let (alice, bob, memory, _) = remote().await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("designer")];
    in_units(&alice, Some(&bob.url()));
    // Bob's node holds a version that moves app's agent into web, and names it as web's participant `designer`.
    let mut theirs = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let moved: Vec<_> = theirs
        .body
        .agents()
        .iter()
        .map(|one| match one.id.as_str() {
            "app-lead" => agency_proto::org_units::Agent::new(
                one.id.clone(),
                one.label.clone(),
                Some(id("web")),
            ),
            _ => one.clone(),
        })
        .collect();
    theirs.body = theirs.body.with_agents(moved);
    bob.replace_kept_version(&theirs);
    with_people(
        &bob,
        "web",
        &[("lead", "web-lead"), ("designer", "app-lead")],
    );
    refresh(&alice.node).await.unwrap();
    let replica = alice
        .node
        .store()
        .load_replica(&id("acme"), &id("web"))
        .unwrap()
        .unwrap();
    assert!(
        replica
            .agent_parties
            .iter()
            .any(|party| party.id.as_str() == "app-lead"),
        "bob's node named it: {replica:?}"
    );
    let listed = agents(&alice).await;
    assert_eq!(org_agent(&listed, "web", "lead"), Some("web-lead"));
    assert_eq!(
        org_agent(&listed, "web", "designer"),
        None,
        "app-lead is app's, whatever web's node says"
    );
}

#[tokio::test]
async fn two_participants_that_claim_one_agent_both_go_without_it() {
    let (alice, memory, _) = ready().await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("swe-1")];
    in_units(&alice, None);
    with_people(
        &alice,
        "app",
        &[("lead", "app-lead"), ("swe-1", "app-lead")],
    );
    let listed = agents(&alice).await;
    assert_eq!(org_agent(&listed, "app", "lead"), None, "{listed:?}");
    assert_eq!(org_agent(&listed, "app", "swe-1"), None);
}

#[tokio::test]
async fn a_team_names_at_most_two_hundred_parties_the_first_by_name_so_its_answer_is_never_dropped()
{
    let (alice, _, _) = ready().await;
    let units = json!([
        { "id": "product", "label": "Product", "head": "alice" },
        { "id": "app", "label": "App", "parent": "product", "team": { "node": alice.url() } },
    ]);
    let agents: Vec<Value> = (0..250)
        .map(|n| json!({ "id": format!("agent-{n:03}"), "label": "Agent", "unit": "app" }))
        .collect();
    put_org_in_units(
        &alice,
        units,
        json!(agents),
        &[("alice", "product")],
        "product",
    );
    let names: Vec<(String, String)> = (0..250)
        .map(|n| (format!("a{n:03}"), format!("agent-{n:03}")))
        .collect();
    let pairs: Vec<(&str, &str)> = names
        .iter()
        .map(|(name, who)| (name.as_str(), who.as_str()))
        .collect();
    with_people(&alice, "app", &pairs);
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let hosted = alice.node.hosted(&id("acme"), &id("app")).unwrap();
    let entries = agency_core::views::entries_of(&hosted);
    let parties =
        agency_core::views::join_agents(&doc.body, &id("app"), &[], &entries, &[]).parties;
    assert_eq!(parties.len(), 200);
    assert_eq!(
        (parties[0].name.as_str(), parties[199].name.as_str()),
        ("a000", "a199")
    );
}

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

#[tokio::test]
async fn a_snapshot_of_a_team_here_says_which_participant_is_which_org_agent() {
    let (alice, memory, _) = ready().await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("swe-1")];
    in_units(&alice, None);
    with_people(&alice, "app", &[("lead", "app-lead"), ("swe-1", "alice")]);
    let snapshot = snapshot(&alice, "app").await;
    assert_eq!(
        snapshot["agentParties"],
        json!([{ "name": "lead", "id": "app-lead" }]),
        "the agent of the team's unit, and not alice, who is a person: {snapshot}"
    );
}

#[tokio::test]
async fn a_snapshot_of_a_team_elsewhere_names_only_the_agents_this_node_s_definition_lists() {
    let (alice, bob, memory, _) = remote().await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("designer")];
    in_units(&alice, Some(&bob.url()));
    // Bob's node holds a version of the definition that also lists `ghost` as an agent; alice's does not.
    let mut theirs = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let mut listed = theirs.body.agents().to_vec();
    listed.push(agency_proto::org_units::Agent::new(
        id("ghost"),
        "Ghost",
        Some(id("web")),
    ));
    theirs.body = theirs.body.with_agents(listed);
    bob.replace_kept_version(&theirs);
    with_people(&bob, "web", &[("lead", "web-lead"), ("designer", "ghost")]);
    refresh(&alice.node).await.unwrap();
    let snapshot = snapshot(&alice, "web").await;
    assert_eq!(
        snapshot["agentParties"],
        json!([{ "name": "lead", "id": "web-lead" }]),
        "never on the team node's word: {snapshot}"
    );
}

#[tokio::test]
async fn a_snapshot_of_a_team_whose_participants_are_no_agent_of_the_org_says_only_the_agent_that_is_away(
) {
    let (alice, memory, _) = ready().await;
    memory.lock().unwrap().people = vec![agent("swe-1")];
    in_units(&alice, None);
    with_people(&alice, "app", &[("swe-1", "alice")]);
    let snapshot = snapshot(&alice, "app").await;
    // `swe-1` is a participant of the runtime that no agent of the org is, so it is joined to none; the org's
    // `app-lead` is in the team's reach and no participant is it, so it is said as away, under its own id.
    assert_eq!(
        snapshot["agentParties"],
        json!([{ "name": "app-lead", "id": "app-lead" }]),
        "{snapshot}"
    );
    let people = snapshot["view"]["people"].as_array().unwrap();
    let away = people.iter().find(|one| one["id"] == "app-lead").unwrap();
    assert_eq!(away["state"], "away");
    assert!(away.get("talkWith").is_none(), "{away}");
}

#[tokio::test]
async fn a_snapshot_of_a_team_with_no_agent_of_the_org_in_its_reach_leaves_agent_parties_out() {
    let (alice, memory, _) = ready().await;
    memory.lock().unwrap().people = vec![agent("swe-1")];
    in_units(&alice, None);
    // The org's agents are moved out of the team's reach: into a unit no team holds.
    let mut doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let elsewhere: Vec<_> = doc
        .body
        .agents()
        .iter()
        .map(|agent| {
            agency_proto::org_units::Agent::new(agent.id.clone(), agent.label.clone(), None)
        })
        .collect();
    doc.body = doc.body.with_agents(elsewhere);
    alice.replace_kept_version(&doc);
    with_people(&alice, "app", &[("swe-1", "alice")]);
    let snapshot = snapshot(&alice, "app").await;
    assert!(
        snapshot.get("agentParties").is_none(),
        "left out, not an empty list: {snapshot}"
    );
    assert!(snapshot["view"]["people"]
        .as_array()
        .unwrap()
        .iter()
        .all(|one| one["state"] != "away"));
}

#[tokio::test]
async fn a_participant_that_a_team_node_elsewhere_names_for_two_agents_is_said_of_neither() {
    let (alice, memory, _) = ready().await;
    memory.lock().unwrap().people = vec![agent("swe-1")];
    let mut view: Value =
        serde_json::from_str(include_str!("../../../testdata/teamview.sample.json")).unwrap();
    view["team"] = json!("web");
    view["people"][0]["talkWith"] = json!("lead");
    let parties = json!([
        { "name": "lead", "id": "web-lead" },
        { "name": "lead", "id": "web-qa" },
        { "name": "backend", "id": "web-backend" },
    ]);
    let answer = json!({ "view": view, "mayMessage": true, "takesCustody": ["hardware"], "agentParties": parties });
    let node = answering(answer.to_string()).await;
    common::talk::place_web_at(&alice, &node);
    in_units(&alice, Some(&node));
    with_agent(&alice, &alice, "web-qa", "web");
    with_agent(&alice, &alice, "web-backend", "web");
    refresh(&alice.node).await.unwrap();
    let snapshot = snapshot(&alice, "web").await;
    let said: Vec<&Value> = snapshot["agentParties"]
        .as_array()
        .unwrap()
        .iter()
        .collect();
    assert!(
        said.iter().all(|party| party["name"] != "lead"),
        "the node named lead for two agents, so neither is said: {snapshot}"
    );
    assert!(
        said.iter().any(|party| party["name"] == "backend"),
        "backend stays: {snapshot}"
    );
    let listed = agents(&alice).await;
    assert_eq!(org_agent(&listed, "web", "lead"), None, "{listed:?}");
}

#[tokio::test]
async fn a_person_a_team_node_names_that_this_node_does_not_put_in_the_team_keeps_no_participant_from_its_agent(
) {
    let (alice, memory, _) = ready().await;
    memory.lock().unwrap().people = vec![agent("swe-1")];
    let mut view: Value =
        serde_json::from_str(include_str!("../../../testdata/teamview.sample.json")).unwrap();
    view["team"] = json!("web");
    // The team's node says `backend` is a person of the org; this node's definition has no such person in web.
    let answer = json!({
        "view": view,
        "mayMessage": true,
        "takesCustody": ["hardware"],
        "personParties": [{ "name": "backend", "id": "mallory" }],
    });
    let node = answering(answer.to_string()).await;
    common::talk::place_web_at(&alice, &node);
    in_units(&alice, Some(&node));
    with_agent(&alice, &alice, "backend", "web");
    refresh(&alice.node).await.unwrap();
    let snapshot = snapshot(&alice, "web").await;
    assert!(
        snapshot["agentParties"]
            .as_array()
            .unwrap()
            .iter()
            .any(|party| party["name"] == "backend" && party["id"] == "backend"),
        "the node's word on a person is not taken: {snapshot}"
    );
}

#[tokio::test]
async fn a_name_that_a_team_node_gives_to_an_agent_and_to_a_person_is_said_of_neither() {
    let (alice, memory, _) = ready().await;
    memory.lock().unwrap().people = vec![agent("swe-1")];
    let mut view: Value =
        serde_json::from_str(include_str!("../../../testdata/teamview.sample.json")).unwrap();
    view["team"] = json!("web");
    let answer = json!({
        "view": view,
        "mayMessage": true,
        "takesCustody": ["hardware"],
        "agentParties": [{ "name": "lead", "id": "web-lead" }],
        "personParties": [{ "name": "lead", "id": "alice" }],
    });
    let node = answering(answer.to_string()).await;
    common::talk::place_web_at(&alice, &node);
    common::put_org_in_units(
        &alice,
        json!([
            { "id": "product", "label": "Product", "head": "alice" },
            { "id": "web", "label": "Web", "parent": "product", "team": { "node": node } },
        ]),
        json!([{ "id": "web-lead", "label": "Web lead", "unit": "web" }]),
        &[("alice", "web")],
        "product",
    );
    refresh(&alice.node).await.unwrap();
    let snapshot = snapshot(&alice, "web").await;
    assert!(
        snapshot.get("agentParties").is_none(),
        "lead is an agent's and a person's: neither is said: {snapshot}"
    );
    assert!(
        snapshot.get("personParties").is_none(),
        "lead is an agent's and a person's: neither is said: {snapshot}"
    );
}

/// Alice's kept version of the org with one more agent, `id` in the unit `unit`.
fn with_agent(running: &Running, alice: &Running, agent_id: &str, unit: &str) {
    let mut doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let mut listed = doc.body.agents().to_vec();
    listed.push(agency_proto::org_units::Agent::new(
        id(agent_id),
        agent_id,
        Some(id(unit)),
    ));
    doc.body = doc.body.with_agents(listed);
    running.replace_kept_version(&doc);
}

#[tokio::test]
async fn an_org_agent_that_two_participants_of_a_team_here_name_is_said_of_neither() {
    let (alice, memory, _) = ready().await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("swe-1"), agent("qa")];
    in_units(&alice, None);
    with_agent(&alice, &alice, "app-qa", "app");
    with_people(
        &alice,
        "app",
        &[
            ("lead", "app-lead"),
            ("swe-1", "app-lead"),
            ("qa", "app-qa"),
        ],
    );
    let snapshot = snapshot(&alice, "app").await;
    assert_eq!(
        snapshot["agentParties"],
        json!([{ "name": "qa", "id": "app-qa" }]),
        "app-lead is named twice, so neither is said; app-qa stays: {snapshot}"
    );
}

#[tokio::test]
async fn an_org_agent_that_a_team_node_elsewhere_names_twice_is_said_of_neither() {
    let (alice, bob, memory, _) = remote().await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("designer"), agent("qa")];
    in_units(&alice, Some(&bob.url()));
    with_agent(&alice, &alice, "web-qa", "web");
    with_agent(&bob, &alice, "web-qa", "web");
    with_people(
        &bob,
        "web",
        &[
            ("lead", "web-lead"),
            ("designer", "web-lead"),
            ("qa", "web-qa"),
        ],
    );
    refresh(&alice.node).await.unwrap();
    let snapshot = snapshot(&alice, "web").await;
    assert_eq!(
        snapshot["agentParties"],
        json!([{ "name": "qa", "id": "web-qa" }]),
        "the other node made a pair for web-lead: neither is said; web-qa stays: {snapshot}"
    );
}
