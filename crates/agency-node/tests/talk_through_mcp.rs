//! A conversation with an agent end to end (agency#808), with the agent's side through `agency mcp`: the message
//! alice's phone signs reaches the agent's session, the agent reads it with `my_requests` and answers it with
//! `talk_reply`, and the answer is what alice's conversation and her push read, for a team on her node and for one on
//! another node. The runtime is the memory one, which puts a `talkReply` in its feed as a harness does.
mod common;

use agency_core::conversations::{read_runtime, read_team_node, replies_for};
use agency_core::outbox::deliver_due;
use agency_node::mcp::{Agent, LoopbackNode, Server};
use agency_proto::{AccountKey, EnvelopeId};
use common::talk::{delivered, ready, remote, send, written, Memory, MESSAGES};
use common::{body, get, id, Running, TOKEN};
use reqwest::StatusCode;
use serde_json::{json, Value};

const WEB: &str = "/api/orgs/acme/teams/web/messages";

/// What the owner's client reads, with the token the owner's clients hold.
async fn read(running: &Running, path: &str) -> Value {
    let (status, read) = body(
        get(running, path)
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{read}");
    read
}

/// `agency mcp --org acme --team <team> --as lead`, over loopback to `running`, the node the team runs on.
fn lead_of(running: &Running, team: &str) -> Server<LoopbackNode> {
    let agent = Agent {
        org: id("acme"),
        team: id(team),
        name: "lead".into(),
    };
    Server::new(agent, LoopbackNode::new(running.url()).unwrap())
}

/// A tool's answer: its text, which must not be an error.
async fn tool(server: &Server<LoopbackNode>, name: &str, arguments: Value) -> String {
    let call = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } });
    let answer = server.handle(call).await.unwrap();
    assert_eq!(answer["result"]["isError"], false, "{name}: {answer}");
    answer["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// alice's phone signs a message to `team`'s `lead`, her node sends it, and the runtime puts it in the session.
async fn written_and_delivered(
    alice: &Running,
    path: &str,
    team: &str,
    memory: &Memory,
    phone: &AccountKey,
    text: &str,
) -> EnvelopeId {
    let signed = written(alice, phone, team, text);
    assert_eq!(send(alice, path, &signed).await.0, StatusCode::ACCEPTED);
    deliver_due(&alice.node).await.unwrap();
    let message = signed.body.id;
    assert!(
        memory
            .lock()
            .unwrap()
            .messages
            .iter()
            .any(|taken| taken.signed.body.id == message),
        "the runtime has the message"
    );
    memory
        .lock()
        .unwrap()
        .conversation
        .push(delivered(alice, &message));
    message
}

/// The agent finds the message with `my_requests`, as yet unanswered, and answers it with `talk_reply`.
async fn answered_through_mcp(server: &Server<LoopbackNode>, message: &EnvelopeId, text: &str) {
    let inbox: Value = serde_json::from_str(&tool(server, "my_requests", json!({})).await).unwrap();
    let found = inbox["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["id"] == message.as_str())
        .unwrap_or_else(|| panic!("my_requests lists the message: {inbox}"))
        .clone();
    assert_eq!(found["isAnswered"], false, "{found}");
    tool(
        server,
        "talk_reply",
        json!({ "message": message.as_str(), "text": text }),
    )
    .await;
}

/// The conversation alice's client reads: her message, then the agent's answer.
async fn conversation(alice: &Running, team: &str) -> Value {
    read(
        alice,
        &format!("/api/orgs/acme/teams/{team}/conversations/lead"),
    )
    .await
}

#[tokio::test]
async fn a_team_here_the_agents_mcp_answer_is_the_reply_the_owner_reads() {
    let (alice, memory, phone) = ready().await;
    let message =
        written_and_delivered(&alice, MESSAGES, "app", &memory, &phone, "Where are we?").await;
    read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();
    let lead = lead_of(&alice, "app");
    answered_through_mcp(&lead, &message, "Done by Friday.").await;
    let read_back = read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();
    assert_eq!(read_back.replies, 1, "the answer is read back as a reply");

    let conversation = conversation(&alice, "app").await;
    let entries = conversation["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 2, "{conversation}");
    assert_eq!(
        (entries[0]["text"].as_str(), entries[0]["state"].as_str()),
        (Some("Where are we?"), Some("delivered"))
    );
    assert_eq!(
        (entries[1]["kind"].as_str(), entries[1]["text"].as_str()),
        (Some("reply"), Some("Done by Friday.")),
        "{conversation}"
    );
    assert_eq!(conversation["isAwaitingReply"], false);
    let list = read(&alice, "/api/conversations").await;
    assert_eq!(list["agents"][0]["isAwaitingReply"], false, "{list}");
    assert_eq!(
        replies_for(&alice.node)
            .unwrap()
            .iter()
            .map(|reply| (reply.talk_with.as_str(), reply.is_held))
            .collect::<Vec<_>>(),
        [("lead", false)],
        "the push pass tells alice of the answer"
    );

    let inbox: Value = serde_json::from_str(&tool(&lead, "my_requests", json!({})).await).unwrap();
    assert_eq!(
        inbox["messages"][0]["isAnswered"], true,
        "the agent sees its answer given: {inbox}"
    );
}

#[tokio::test]
async fn a_team_on_another_node_the_agents_mcp_answer_comes_home_to_the_owner() {
    let (alice, bob, memory, phone) = remote().await;
    let message =
        written_and_delivered(&alice, WEB, "web", &memory, &phone, "Is the page up?").await;
    read_runtime(&bob.node, &id("acme"), &id("web"), 0)
        .await
        .unwrap();
    // The agent runs beside bob's node, so its `agency mcp` calls bob's node.
    answered_through_mcp(&lead_of(&bob, "web"), &message, "It is, since noon.").await;
    read_runtime(&bob.node, &id("acme"), &id("web"), 0)
        .await
        .unwrap();
    let home = read_team_node(&alice.node, &id("acme"), &id("web"))
        .await
        .unwrap();
    assert_eq!(home.replies, 1, "the answer comes home");

    let conversation = conversation(&alice, "web").await;
    let entries = conversation["entries"].as_array().unwrap();
    assert_eq!(
        (entries[0]["text"].as_str(), entries[0]["state"].as_str()),
        (Some("Is the page up?"), Some("delivered")),
        "{conversation}"
    );
    assert_eq!(
        (entries[1]["kind"].as_str(), entries[1]["text"].as_str()),
        (Some("reply"), Some("It is, since noon.")),
        "{conversation}"
    );
    assert!(
        entries[1].get("isWrittenAgain").is_none(),
        "a first answer carries no mark: {conversation}"
    );
    assert_eq!(conversation["isAwaitingReply"], false);
    assert_eq!(replies_for(&alice.node).unwrap().len(), 1);
}

#[tokio::test]
async fn an_answer_the_harness_holds_reaches_the_owner_as_held_with_no_text() {
    let (alice, memory, phone) = ready().await;
    let message = written_and_delivered(&alice, MESSAGES, "app", &memory, &phone, "The key?").await;
    read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();
    memory.lock().unwrap().holds_talk_replies = true;
    let lead = lead_of(&alice, "app");
    answered_through_mcp(&lead, &message, "sk-not-a-real-key-0123456789").await;
    read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();

    let conversation = conversation(&alice, "app").await;
    let entries = conversation["entries"].as_array().unwrap();
    assert_eq!(entries[1]["kind"], "held", "{conversation}");
    assert!(
        !conversation.to_string().contains("sk-not-a-real-key"),
        "the held answer's text reaches no client: {conversation}"
    );
    assert_eq!(
        replies_for(&alice.node)
            .unwrap()
            .iter()
            .map(|reply| reply.is_held)
            .collect::<Vec<_>>(),
        [true]
    );
}

#[tokio::test]
async fn an_agent_whose_answer_was_held_writes_it_again_and_the_owner_reads_the_held_row_then_the_reply(
) {
    let (alice, memory, phone) = ready().await;
    let message = written_and_delivered(&alice, MESSAGES, "app", &memory, &phone, "The key?").await;
    read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();
    memory.lock().unwrap().holds_talk_replies = true;
    let lead = lead_of(&alice, "app");
    answered_through_mcp(&lead, &message, "sk-not-a-real-key-0123456789").await;
    read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();
    assert_eq!(
        conversation(&alice, "app").await["isAwaitingReply"],
        true,
        "a held answer is no answer"
    );

    // `answered_through_mcp` finds the message unanswered again, and the second answer is not held.
    memory.lock().unwrap().holds_talk_replies = false;
    answered_through_mcp(
        &lead,
        &message,
        "It is in the vault, under the team's name.",
    )
    .await;
    read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();
    let conversation = conversation(&alice, "app").await;
    let entries: Vec<(&str, Option<&str>)> = conversation["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| (entry["kind"].as_str().unwrap(), entry["text"].as_str()))
        .collect();
    assert_eq!(
        entries,
        [
            ("message", Some("The key?")),
            ("held", None),
            ("reply", Some("It is in the vault, under the team's name."))
        ],
        "{conversation}"
    );
    assert_eq!(conversation["isAwaitingReply"], false);
    assert_eq!(
        conversation["entries"][2]["isWrittenAgain"], true,
        "the owner reads that the reply was written again after a held answer (RED-118): {conversation}"
    );
    let inbox: Value = serde_json::from_str(&tool(&lead, "my_requests", json!({})).await).unwrap();
    assert_eq!(inbox["messages"][0]["isAnswered"], true, "{inbox}");

    let runs = memory.lock().unwrap().talk_replies.len();
    let call = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "talk_reply", "arguments": { "message": message.as_str(), "text": "Once more." } } });
    let again = lead.handle(call).await.unwrap();
    assert_eq!(again["result"]["isError"], true, "{again}");
    assert_eq!(
        memory.lock().unwrap().talk_replies.len(),
        runs,
        "an answered message is refused before the runtime"
    );
}

#[tokio::test]
async fn two_messages_answered_one_after_the_other_are_two_replies_each_to_its_own_message() {
    let (alice, memory, phone) = ready().await;
    let first = written_and_delivered(&alice, MESSAGES, "app", &memory, &phone, "First?").await;
    // A later message, so that it is not refused as a copy of the first.
    alice
        .clock
        .advance(agency_proto::clock::Duration::seconds(1));
    let second = written_and_delivered(&alice, MESSAGES, "app", &memory, &phone, "Second?").await;
    read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();
    let lead = lead_of(&alice, "app");

    // The agent answers the older message first.
    answered_through_mcp(&lead, &first, "First: yes.").await;
    let read_back = read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();
    assert_eq!(read_back.replies, 1);
    answered_through_mcp(&lead, &second, "Second: no.").await;
    let read_back = read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();
    assert_eq!(read_back.replies, 1, "the second answer is a new reply");

    let conversation = conversation(&alice, "app").await;
    let replies: Vec<(&str, &str)> = conversation["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["kind"] == "reply")
        .map(|entry| {
            (
                entry["inReplyTo"][0].as_str().unwrap(),
                entry["text"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        replies,
        [
            (first.as_str(), "First: yes."),
            (second.as_str(), "Second: no.")
        ],
        "{conversation}"
    );
    assert_eq!(replies_for(&alice.node).unwrap().len(), 2);
}
