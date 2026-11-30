//! On a node behind Access, the owner is who Access says it is: a process on the node's machine reads
//! over loopback but cannot write as the owner.
mod common;

use common::access::{access_token, behind_access, PUBLIC_HOST};
use common::{get, Running, TOKEN};
use serde_json::{json, Value};

fn push_token() -> Value {
    json!({ "token": "ab12".repeat(16), "environment": "sandbox", "label": "iPhone" })
}

/// A write over loopback with the page's token: everything a local process can get.
async fn local_write(running: &Running) -> (u16, Value) {
    let response = reqwest::Client::new()
        .post(format!("{}/api/push/tokens", running.url()))
        .header("x-agency-token", TOKEN)
        .json(&push_token())
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

async fn owner_write(running: &Running) -> u16 {
    reqwest::Client::new()
        .post(format!("{}/api/push/tokens", running.url()))
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1")
        .header(
            "cf-access-jwt-assertion",
            access_token("alice@example.com", |_| {}),
        )
        .header("x-agency-token", TOKEN)
        .json(&push_token())
        .send()
        .await
        .unwrap()
        .status()
        .as_u16()
}

#[tokio::test]
async fn behind_access_loopback_reads_but_writes_only_through_access() {
    let running = behind_access(None).await;
    let read = get(&running, "/api/me").send().await.unwrap().status();
    assert_eq!(read, 200, "a local read is still let in");

    let (status, answer) = local_write(&running).await;
    assert_eq!(status, 403, "{answer}");
    assert!(
        answer["error"].as_str().unwrap().contains("behind Access"),
        "{answer}"
    );
    let delete = reqwest::Client::new()
        .delete(format!(
            "{}/api/push/tokens/{}",
            running.url(),
            "ab12".repeat(16)
        ))
        .header("x-agency-token", TOKEN)
        .send()
        .await
        .unwrap();
    assert_eq!(delete.status(), 403, "a DELETE is a write too");

    assert_eq!(
        owner_write(&running).await,
        200,
        "the owner, through Access"
    );
}

#[tokio::test]
async fn a_malformed_access_setting_does_not_make_loopback_the_owner_again() {
    let mut running = behind_access(None).await;
    running
        .node
        .update_config(|config| {
            if let Some(access) = config.access.as_mut() {
                access.audience = "not an audience".into();
            }
        })
        .unwrap();
    running.stop().await;
    running.start().await;
    let (status, answer) = local_write(&running).await;
    assert_eq!(status, 403, "{answer}");
}

#[tokio::test]
async fn without_access_the_machine_is_the_owner() {
    let (running, _) = common::alice().await;
    let (status, answer) = local_write(&running).await;
    assert_eq!(status, 200, "{answer}");
}

/// A write over loopback with the page's token to `path`.
async fn local_post(running: &Running, path: &str, body: Value) -> (u16, Value) {
    let response = reqwest::Client::new()
        .post(format!("{}{path}", running.url()))
        .header("x-agency-token", TOKEN)
        .json(&body)
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

/// `agency mcp` acts as one agent of a team, never as the owner (agency#1167): behind Access its writes come over
/// loopback, while every write of the owner's own still needs the owner's sign-in.
#[tokio::test]
async fn behind_access_an_agent_writes_over_loopback_and_the_owners_writes_stay_refused() {
    let (running, memory) = common::access::behind_access_with_runtime(None).await;
    memory.lock().unwrap().people = vec![common::talk::agent("backend")];
    let place = agency_proto::org::TeamPlace::new(common::id("app"), "app", running.url());
    agency_core::orgs::add_team(&running.node, &common::id("acme"), place).unwrap();
    running
        .node
        .update_config(|config| {
            let runtime = agency_core::config::RuntimeCommand::of(vec!["/nonexistent".into()]);
            config.teams.push(agency_core::config::HostedTeam::new(
                common::id("acme"),
                common::id("app"),
                common::id("alice"),
                runtime,
            ))
        })
        .unwrap();
    let tools = "/api/orgs/acme/teams/app/agents/backend";
    let question = json!({ "kind": "question", "title": "May I merge?" });

    let (status, asked) = local_post(&running, &format!("{tools}/ask"), question.clone()).await;
    assert_eq!(status, 200, "an agent's write over loopback: {asked}");
    let request = asked["id"].clone();
    let (status, said) = local_post(
        &running,
        &format!("{tools}/reply"),
        json!({ "request": request, "text": "More context." }),
    )
    .await;
    assert_eq!(status, 200, "{said}");
    let (status, said) = local_post(
        &running,
        &format!("{tools}/close"),
        json!({ "request": request }),
    )
    .await;
    assert_eq!(
        status, 409,
        "let in, and refused by the runtime only because the request waits for the owner: {said}"
    );

    let (status, said) = local_write(&running).await;
    assert_eq!(status, 403, "the owner's own write stays refused: {said}");
    let (status, _) = local_post(&running, &format!("{tools}/ask/again"), question).await;
    assert_ne!(status, 200, "only the agent routes themselves");

    let agent = agency_node::mcp::Agent {
        org: common::id("acme"),
        team: common::id("app"),
        name: "backend".into(),
    };
    let node = agency_node::mcp::LoopbackNode::new(running.url()).unwrap();
    let server = agency_node::mcp::Server::new(agent, node);
    let call = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "ask_owner", "arguments": { "title": "Through the MCP" } } });
    let answer = server.handle(call).await.unwrap();
    assert_eq!(answer["result"]["isError"], false, "{answer}");
}
