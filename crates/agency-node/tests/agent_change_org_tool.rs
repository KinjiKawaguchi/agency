//! `change_org` of `agency mcp` (agency#4632), on the node the agent runs from: the change the agent states is signed
//! with the delegation's key and sent to the root's node, which marks it, holds it for its owner or refuses it; the tool
//! says which, and a key that holds no delegation gives no tool at all.
mod common;

use agency_node::mcp::{Agent, HeldUnit, LoopbackNode, OpenNode, Server};
use agency_proto::AccountKey;
use common::agent_unit::{acme, agent_key, current, delegated_on_two_nodes as delegated};
use common::{id, Running};
use serde_json::{json, Value};
use std::sync::Arc;

fn on(running: &Running) -> OpenNode {
    let node = running.node.clone();
    Box::new(move || Ok(node.clone()))
}

fn acting_as(name: &str) -> Agent {
    Agent {
        org: acme(),
        team: id("dev"),
        name: name.into(),
    }
}

fn server(bob: &Running, key: AccountKey) -> Server<LoopbackNode> {
    let agent = acting_as("scout");
    let held = HeldUnit::new(on(bob), &agent, id("dev"), key).unwrap();
    let node = LoopbackNode::new(format!("http://127.0.0.1:{}", bob.port)).unwrap();
    Server::new(agent, node).holding_unit(Arc::new(held))
}

async fn change(server: &Server<LoopbackNode>, arguments: Value) -> (String, bool) {
    let call = json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "change_org", "arguments": arguments }
    });
    let answer = server.handle(call).await.unwrap()["result"].clone();
    let text = answer["content"][0]["text"].as_str().unwrap().to_owned();
    (text, answer["isError"].as_bool().unwrap())
}

fn hire(name: &str) -> Value {
    json!({ "agents": [{ "id": name, "label": name, "unit": "dev" }], "note": "staffing" })
}

#[tokio::test]
async fn a_change_inside_the_reach_is_marked_by_the_roots_node_and_written_as_the_agents_own() {
    let (alice, bob) = delegated(5, 0).await;
    let (said, is_error) = change(&server(&bob, agent_key()), hire("worker")).await;
    assert!(!is_error, "{said}");
    let marked = current(&alice);
    assert!(
        said.contains(&format!("version {}", marked.body.version)),
        "{said}"
    );
    assert_eq!(marked.unit, Some(id("dev")));
    assert_eq!(marked.note.as_deref(), Some("staffing"));
    let worker = marked
        .body
        .agents()
        .iter()
        .find(|one| one.id == id("worker"))
        .unwrap();
    assert_eq!(worker.added_by(), Some(&id("scout")));
    assert_eq!(current(&bob), marked, "kept on the agent's node");
}

#[tokio::test]
async fn a_change_past_the_delegations_limits_is_held_and_nothing_is_signed() {
    let (alice, bob) = delegated(5, 0).await;
    let server = server(&bob, agent_key());
    assert!(!change(&server, hire("w1")).await.1);
    let hired = current(&alice);
    let (said, is_error) = change(&server, json!({ "remove": { "agents": ["w1"] } })).await;
    assert!(!is_error, "{said}");
    assert!(said.contains("holds the change for the owner"), "{said}");
    assert_eq!(current(&alice), hired, "nothing more was signed");
}

#[tokio::test]
async fn what_the_root_refuses_comes_back_as_a_tool_error_and_nothing_is_signed() {
    let (alice, bob) = delegated(1, 0).await;
    let server = server(&bob, agent_key());
    assert!(!change(&server, hire("w1")).await.1);
    let first = current(&alice);
    let (said, is_error) = change(&server, hire("w2")).await;
    assert!(is_error, "past the hour's limit: {said}");
    assert!(said.starts_with("Refused"), "{said}");
    let outside = json!({ "units": [{ "id": "top", "label": "Top!" }] });
    let (said, is_error) = change(&server, outside).await;
    assert!(is_error, "the delegated unit's own record: {said}");
    assert_eq!(current(&alice), first);
}

#[tokio::test]
async fn a_key_the_unit_is_not_delegated_with_holds_nothing() {
    let (_alice, bob) = delegated(5, 0).await;
    let other = AccountKey::from_seed([0x73; 32]);
    let scout = acting_as("scout");
    let refused = HeldUnit::new(on(&bob), &scout, id("dev"), other)
        .err()
        .unwrap();
    assert!(refused.contains("another key"), "{refused}");
    let refused = HeldUnit::new(on(&bob), &scout, id("top"), agent_key())
        .err()
        .unwrap();
    assert!(refused.contains("delegated to no agent"), "{refused}");
}

#[tokio::test]
async fn a_server_that_acts_as_another_agent_than_the_delegations_holds_nothing() {
    let (_alice, bob) = delegated(5, 0).await;
    let refused = HeldUnit::new(on(&bob), &acting_as("worker"), id("dev"), agent_key())
        .err()
        .unwrap();
    assert!(refused.contains("delegated to scout"), "{refused}");
    let refused = HeldUnit::new(on(&bob), &acting_as("Not An Id"), id("dev"), agent_key())
        .err()
        .unwrap();
    assert!(refused.contains("no agent of org acme"), "{refused}");
}

#[tokio::test]
async fn the_tool_is_listed_only_for_a_server_that_holds_a_unit() {
    let (_alice, bob) = delegated(5, 0).await;
    let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
    let names = |answer: Value| -> Vec<String> {
        answer["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap().to_owned())
            .collect()
    };
    let holding = names(
        server(&bob, agent_key())
            .handle(list.clone())
            .await
            .unwrap(),
    );
    assert!(holding.contains(&"change_org".to_owned()), "{holding:?}");
    let agent = Agent {
        org: acme(),
        team: id("dev"),
        name: "scout".into(),
    };
    let node = LoopbackNode::new(format!("http://127.0.0.1:{}", bob.port)).unwrap();
    let plain = Server::new(agent, node);
    assert!(!names(plain.handle(list).await.unwrap()).contains(&"change_org".to_owned()));
    let call = json!({
        "jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": { "name": "change_org", "arguments": hire("worker") }
    });
    let answer = plain.handle(call).await.unwrap()["result"].clone();
    assert_eq!(answer["isError"], true, "no tool without the unit's key");
}

/// alice's node runs the delegated unit `dev` as a team of its own, whose runtime names map to the org's ids as `people`
/// says: the org names no owner for the team, so the node reads its own entry.
fn dev_runs_on(alice: &Running, people: &[(&str, &str)]) {
    let url = alice.node.config().url.clone();
    let place: agency_core::reorganize::Reorganization =
        serde_json::from_value(json!({ "units": [{ "id": "dev", "node": url }] })).unwrap();
    agency_core::reorganize::reorganize(&alice.node, &acme(), &place).unwrap();
    let people = people
        .iter()
        .map(|(name, who)| ((*name).to_owned(), id(who)))
        .collect();
    alice
        .node
        .update_config(|config| {
            let runtime = config.teams[0].runtime.clone();
            let dev = agency_core::config::HostedTeam::new(acme(), id("dev"), id("alice"), runtime)
                .with_people(people);
            config.teams = config.teams.iter().cloned().chain([dev]).collect();
        })
        .unwrap();
}

/// The id the server acts as is the one the team's `people` maps its name to, never the name read as an id: a team that
/// maps `scout` to `worker` has a server started as `scout` act as `worker`, which holds no delegation, and one that maps
/// `lead` to `scout` has a server started as `lead` act as the holder.
#[tokio::test]
async fn the_agent_a_server_acts_as_is_the_one_the_teams_people_map_its_name_to() {
    let (alice, _bob) = delegated(5, 0).await;
    dev_runs_on(&alice, &[("scout", "worker"), ("lead", "scout")]);
    let mapped = alice.node.hosted(&acme(), &id("dev")).unwrap().people;
    assert_eq!(
        mapped.get("scout"),
        Some(&id("worker")),
        "the node reads the mapping"
    );
    let refused = HeldUnit::new(on(&alice), &acting_as("scout"), id("dev"), agent_key())
        .err()
        .unwrap();
    assert!(
        refused.contains("delegated to scout") && refused.contains("(worker of the org)"),
        "{refused}"
    );
    assert!(
        HeldUnit::new(on(&alice), &acting_as("lead"), id("dev"), agent_key()).is_ok(),
        "lead is the holder on this team"
    );
}
