//! An agent writes to an agent of another team through `agency mcp` (agency#1373): `message_agent` and
//! `my_messages`, the check that it writes as an agent its team's runtime offers, and the pass that tells a queued
//! agent message again until it is taken or its hour is over.
mod common;

use agency_core::agent_messages::{retell_due, SentState};
use agency_node::mcp::{Agent, LoopbackNode, Server};
use agency_proto::view::PersonStatus;
use common::talk::{agent, two_teams};
use common::{id, Running};
use serde_json::{json, Value};

/// `agency mcp --org acme --team <team> --as <name>`, over loopback to `running`.
fn as_agent(running: &Running, team: &str, name: &str) -> Server<LoopbackNode> {
    let agent = Agent {
        org: id("acme"),
        team: id(team),
        name: name.into(),
    };
    Server::new(agent, LoopbackNode::new(running.url()).unwrap())
}

/// A tool's answer: its text, and whether it is an error.
async fn tool(server: &Server<LoopbackNode>, name: &str, arguments: Value) -> (String, bool) {
    let call = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } });
    let answer = server.handle(call).await.unwrap();
    let text = answer["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_owned();
    (text, answer["result"]["isError"] == true)
}

async fn log(server: &Server<LoopbackNode>) -> Value {
    let (text, is_error) = tool(server, "my_messages", json!({})).await;
    assert!(!is_error, "{text}");
    serde_json::from_str(&text).unwrap()
}

fn finding() -> Value {
    json!({ "team": "app", "to": "author", "text": "Line 40 drops the error. Can you fix it?" })
}

#[tokio::test]
async fn a_reviewer_asks_the_author_on_another_node_through_its_tools() {
    let (alice, app, bob, _) = two_teams().await;
    let reviewer = as_agent(&bob, "web", "reviewer");
    let (said, is_error) = tool(&reviewer, "message_agent", finding()).await;
    assert!(!is_error, "{said}");
    assert!(said.contains("was taken by the node of team app"), "{said}");

    let handed = app.lock().unwrap().agent_messages.clone();
    assert_eq!(handed.len(), 1);
    assert_eq!(
        (
            handed[0].message.from.as_str(),
            handed[0].message.from_team.as_str()
        ),
        ("reviewer", "web")
    );
    let mine = log(&reviewer).await;
    assert_eq!(mine["sent"][0]["state"], "taken", "{mine}");
    assert_eq!(mine["sent"][0]["to"], "author");
    let theirs = log(&as_agent(&alice, "app", "author")).await;
    assert_eq!(
        (&theirs["taken"][0]["fromTeam"], &theirs["taken"][0]["from"]),
        (&json!("web"), &json!("reviewer")),
        "{theirs}"
    );
    assert_eq!(theirs["taken"][0]["id"], mine["sent"][0]["id"]);
}

#[tokio::test]
async fn only_an_agent_the_teams_runtime_offers_writes() {
    let (_alice, app, bob, web) = two_teams().await;
    let mut carol: PersonStatus = agent("carol");
    carol.kind = agency_proto::view::PersonKind::Human;
    web.lock().unwrap().people = vec![agent("reviewer"), carol];
    for name in ["carol", "nobody"] {
        let (said, is_error) = tool(&as_agent(&bob, "web", name), "message_agent", finding()).await;
        assert!(is_error, "{name}: {said}");
        assert!(
            said.starts_with("Refused (403)") || said.starts_with("Refused (404)"),
            "{name}: {said}"
        );
    }
    assert!(app.lock().unwrap().agent_messages.is_empty());
    assert!(
        bob.node.store().agent_messages_sent(&id("acme")).is_empty(),
        "nothing kept"
    );
}

#[tokio::test]
async fn a_queued_message_is_told_again_until_it_is_taken() {
    let (alice, app, bob, _) = two_teams().await;
    // The pass runs every 30 seconds: a notice made at the same instant would be a copy of the one before.
    let half_a_minute = || {
        for running in [&alice, &bob] {
            running
                .clock
                .advance(agency_proto::clock::Duration::seconds(30));
        }
    };
    app.lock().unwrap().refuses_agent_op = Some(agency_proto::runtime::RuntimeError {
        status: 503,
        message: "busy".into(),
    });
    let reviewer = as_agent(&bob, "web", "reviewer");
    let (said, is_error) = tool(&reviewer, "message_agent", finding()).await;
    assert!(!is_error, "{said}");
    assert!(said.contains("is queued"), "{said}");
    assert_eq!(log(&reviewer).await["sent"][0]["state"], "queued");

    half_a_minute();
    let still = retell_due(&bob.node).await.unwrap();
    assert_eq!((still.queued, still.taken), (1, 0));
    app.lock().unwrap().refuses_agent_op = None;
    half_a_minute();
    let retold = retell_due(&bob.node).await.unwrap();
    assert_eq!((retold.queued, retold.taken), (0, 1));
    assert_eq!(log(&reviewer).await["sent"][0]["state"], "taken");
    assert_eq!(app.lock().unwrap().agent_messages.len(), 1);
    let again = retell_due(&bob.node).await.unwrap();
    assert_eq!(again, Default::default(), "nothing is told twice");
}

#[tokio::test]
async fn a_message_not_taken_within_its_hour_expires_and_is_not_told_again() {
    let (alice, app, bob, _) = two_teams().await;
    app.lock().unwrap().refuses_agent_op = Some(agency_proto::runtime::RuntimeError {
        status: 503,
        message: "busy".into(),
    });
    let reviewer = as_agent(&bob, "web", "reviewer");
    tool(&reviewer, "message_agent", finding()).await;
    app.lock().unwrap().refuses_agent_op = None;
    for running in [&alice, &bob] {
        running
            .clock
            .advance(agency_proto::clock::Duration::minutes(61));
    }
    let retold = retell_due(&bob.node).await.unwrap();
    assert_eq!((retold.expired, retold.taken), (1, 0));
    let kept = bob.node.store().agent_messages_sent(&id("acme"));
    assert_eq!(kept[0].state, SentState::Expired);
    assert!(app.lock().unwrap().agent_messages.is_empty());
    assert_eq!(retell_due(&bob.node).await.unwrap(), Default::default());
}

#[tokio::test]
async fn a_refusal_reaches_the_agent_in_the_senders_words() {
    let (_alice, _, bob, _) = two_teams().await;
    let reviewer = as_agent(&bob, "web", "reviewer");
    let to_nobody = json!({ "team": "app", "to": "nobody", "text": "hi" });
    let (said, is_error) = tool(&reviewer, "message_agent", to_nobody).await;
    assert!(is_error);
    assert_eq!(
        said,
        "Refused (404): team app has no agent nobody that takes agent messages"
    );
    let mine = log(&reviewer).await;
    assert_eq!(mine["sent"][0]["state"], "refused");
    assert_eq!(
        mine["sent"][0]["reason"],
        "team app has no agent nobody that takes agent messages"
    );
}

#[tokio::test]
async fn an_addressee_on_the_same_node_past_its_share_leaves_the_message_queued() {
    let (alice, app, _bob, _) = two_teams().await;
    // ops, a second team on alice's node, writes to app's author, who took ops' share of the hour already.
    alice
        .node
        .update_config(|config| {
            let command = agency_core::config::RuntimeCommand::of(vec!["/nonexistent".into()]);
            config.teams.push(agency_core::config::HostedTeam::new(
                id("acme"),
                id("ops"),
                id("alice"),
                command,
            ));
        })
        .unwrap();
    let ops = agency_proto::org::TeamPlace::new(id("ops"), "Ops", alice.url());
    agency_core::orgs::add_team(&alice.node, &id("acme"), ops).unwrap();
    let full: Vec<agency_core::agent_messages::TakenRecord> = (0
        ..agency_core::agent_messages::TAKEN_PER_TEAM_PER_HOUR)
        .map(|k| agency_core::agent_messages::TakenRecord {
            id: agency_proto::EnvelopeId::from_bytes([u8::try_from(k).unwrap() + 40; 16]),
            taken_at: alice.node.now_text(),
            from_team: id("ops"),
            from: "planner".into(),
            to: "author".into(),
            is_refused: false,
        })
        .collect();
    alice
        .node
        .store()
        .save_agent_messages_taken(&id("acme"), &id("app"), &full)
        .unwrap();
    let outgoing = agency_core::agent_messages::Outgoing {
        from_team: id("ops"),
        from: "planner".into(),
        team: id("app"),
        to: "author".into(),
        text: "hi".into(),
        in_reply_to: None,
    };
    let sent = agency_core::agent_messages::send(&alice.node, &id("acme"), outgoing).await;
    assert!(
        matches!(sent, Ok(agency_core::agent_messages::Sent::Queued(_))),
        "{sent:?}"
    );
    assert!(app.lock().unwrap().agent_messages.is_empty());
}
