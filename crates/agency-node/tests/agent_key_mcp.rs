//! `agency mcp --key` (agency#1167, step 2): the agent's MCP server signs each call with the agent's key and sends it to
//! the keyed routes, so an agent uses its own tools with no loopback and no owner's token. A node that refuses the key
//! is said when the server starts.
mod common;

use agency_node::mcp::{Agent, KeyedNode, NodeCalls, Server};
use agency_proto::client::node_id;
use agency_proto::clock::{self, OffsetDateTime};
use common::agent_keys::{answer_to, grant_in, key, sign};
use common::talk::agent;
use common::{agency_in, alice, id, Running, TOKEN};
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;

fn backend() -> Agent {
    Agent {
        org: id("acme"),
        team: id("app"),
        name: "backend".into(),
    }
}

/// alice's node with the agent `backend`, on this computer's clock: the server signs with it.
async fn team() -> Running {
    let (alice, memory) = alice().await;
    memory.lock().unwrap().people = vec![agent("backend")];
    alice.clock.set(&clock::format(OffsetDateTime::now_utc()));
    alice
}

fn keyed(alice: &Running, seed: u8) -> KeyedNode {
    let audience = node_id(&alice.node.config().url).unwrap();
    KeyedNode::new(alice.url(), audience, key(seed)).unwrap()
}

fn call(tool: &str, arguments: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": arguments } })
}

#[tokio::test]
async fn with_its_key_an_agent_asks_the_owner_and_the_request_says_so() {
    let alice = team().await;
    grant_in(&alice, "app", 1, "backend");
    let server = Server::new(backend(), keyed(&alice, 1))
        .started()
        .await
        .expect("a granted key");
    let answer = server
        .handle(call("ask_owner", json!({ "title": "May I deploy?" })))
        .await
        .unwrap();
    assert_eq!(answer["result"]["isError"], false, "{answer}");
    let answer = server.handle(call("my_requests", json!({}))).await.unwrap();
    let text = answer["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("May I deploy?"), "{text}");

    // A query is signed as it is sent.
    let node = keyed(&alice, 1);
    let read = node
        .get("/api/orgs/acme/teams/app/agents/backend/agent-messages?limit=5")
        .await
        .unwrap();
    assert_eq!(read.status, 200, "{read:?}");

    let url = format!("{}/api/orgs/acme/teams/app/view", alice.url());
    let view: Value = reqwest::get(url).await.unwrap().json().await.unwrap();
    let asked = view["view"]["requests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|request| request["title"] == "May I deploy?")
        .expect("in the owner's inbox");
    assert_eq!(asked["via"], "agent-key");
}

#[tokio::test]
async fn a_key_the_node_does_not_hold_is_refused_when_the_server_starts() {
    let alice = team().await;
    grant_in(&alice, "app", 1, "backend");
    let said = Server::new(backend(), keyed(&alice, 9))
        .started()
        .await
        .err()
        .expect("a key with no grant");
    assert!(
        said.contains("refused the key for acme/app/backend"),
        "{said}"
    );
    assert!(said.contains("agency agent-key list"), "{said}");

    let elsewhere =
        KeyedNode::new(alice.url(), "0881dc11d90faa5bd241e84dd481c251", key(1)).unwrap();
    let said = Server::new(backend(), elsewhere).started().await.err();
    assert!(said.is_some(), "a call made for another node");

    // The command says so and stops, rather than serving tools that every call would refuse.
    let own = alice.data_dir().with_file_name("keys");
    std::fs::create_dir(&own).unwrap();
    std::fs::set_permissions(&own, std::fs::Permissions::from_mode(0o700)).unwrap();
    let file = own.join("unheld.key");
    std::fs::write(&file, key(9).encoded() + "\n").unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    let mut command = agency_in(&alice.data_dir());
    command
        .args([
            "mcp", "--org", "acme", "--team", "app", "--as", "backend", "--key",
        ])
        .arg(&file);
    let output = tokio::task::spawn_blocking(move || command.output().unwrap())
        .await
        .unwrap();
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{said}");
    assert!(
        said.contains("refused the key for acme/app/backend"),
        "{said}"
    );
}

/// A grant has no scope for the org's numbers: with a key, the server neither offers nor runs the tools that read them,
/// it cannot be started with them, and the node has no keyed route for them.
#[tokio::test]
async fn a_key_has_no_tool_that_reads_the_orgs_numbers() {
    let alice = team().await;
    grant_in(&alice, "app", 1, "backend");
    let numbers = ["funding_forecast", "org_progress", "org_agent_messages"];

    let mut command = agency_in(&alice.data_dir());
    command.args([
        "mcp",
        "--org",
        "acme",
        "--team",
        "app",
        "--as",
        "backend",
        "--key",
        "agent.key",
        "--reads-numbers",
    ]);
    let output = tokio::task::spawn_blocking(move || command.output().unwrap())
        .await
        .unwrap();
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{said}");
    assert!(
        said.contains("--reads-numbers") && said.contains("--key"),
        "{said}"
    );

    let server = Server::new(backend(), keyed(&alice, 1))
        .started()
        .await
        .expect("a granted key");
    let listed = server
        .handle(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }))
        .await
        .unwrap();
    let names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    for tool in numbers {
        assert!(!names.contains(&tool), "{tool} in {names:?}");
        let answer = server.handle(call(tool, json!({}))).await.unwrap();
        assert_eq!(answer["result"]["isError"], true, "{tool}: {answer}");
    }

    // The node: through the tunnel, as a remote agent calls, its own route answers and a numbers route is none, so the
    // request falls to the sign-in and never to the page that carries the owner's write token.
    let own = through_tunnel(&alice, "/fed/v1/teams/acme/app/agents/backend/directory").await;
    assert_eq!(own.status(), reqwest::StatusCode::OK);
    for route in [
        "funding-forecast",
        "funding/forecast",
        "progress",
        "org-agent-messages",
    ] {
        let target = format!("/fed/v1/teams/acme/app/agents/backend/{route}");
        let answer = through_tunnel(&alice, &target).await;
        let status = answer.status();
        let text = answer.text().await.unwrap();
        assert!(!status.is_success(), "{route}: {status} {text}");
        assert!(!text.contains(TOKEN), "{route}: the write token");
    }
}

/// `target` signed with key 1 and sent as the tunnel passes a remote caller's request on.
async fn through_tunnel(alice: &Running, target: &str) -> reqwest::Response {
    let signed = sign(alice, &key(1), "GET", target, b"");
    answer_to(
        alice,
        "GET",
        target,
        b"",
        &signed,
        &[("cf-connecting-ip", "203.0.113.7")],
    )
    .await
}
