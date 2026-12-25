//! A file of a team's conversations or of the agent messages that is there and cannot be read stops what reads it, and
//! is never written over by what writes back what it read: the answer says it could not be read, and the file is as it
//! was (docs/data.md, "conversations/" and "agent-messages/").
mod common;

use agency_core::agent_messages::{copies_of, read_back, retell_due, SentState};
use agency_core::conversations::{conversation, conversation_list, mark_read, replies_for, store};
use agency_core::read_auth::sign_request_for_peer;
use agency_core::routes;
use agency_node::mcp::{Agent, LoopbackNode, Server};
use common::talk::{agent, two_teams};
use common::{alice, id, Running};
use serde_json::{json, Value};

const SPOILED: &str = "{ not json";

fn spoil(running: &Running, relative: &str) -> std::path::PathBuf {
    let path = running.data_dir().join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, SPOILED).unwrap();
    path
}

fn as_agent(running: &Running, team: &str, name: &str) -> Server<LoopbackNode> {
    let agent = Agent {
        org: id("acme"),
        team: id(team),
        name: name.into(),
    };
    Server::new(agent, LoopbackNode::new(running.url()).unwrap())
}

async fn tool(server: &Server<LoopbackNode>, name: &str, arguments: Value) -> (String, bool) {
    let call = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } });
    let answer = server.handle(call).await.unwrap();
    let text = answer["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_owned();
    (text, answer["result"]["isError"] == true)
}

#[tokio::test]
async fn an_agent_message_is_not_kept_over_a_sent_file_that_cannot_be_read() {
    let (_alice, _app, bob, _) = two_teams().await;
    let path = spoil(&bob, "agent-messages/acme/sent.json");
    let reviewer = as_agent(&bob, "web", "reviewer");
    let finding = json!({ "team": "app", "to": "author", "text": "Line 40 drops the error." });

    let (said, is_error) = tool(&reviewer, "message_agent", finding).await;
    assert!(is_error, "{said}");
    assert!(
        said.contains("sent.json") && said.contains("could not be read"),
        "{said}"
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        SPOILED,
        "not written over"
    );

    let (said, is_error) = tool(&reviewer, "my_messages", json!({})).await;
    assert!(is_error, "the log is not a shorter list: {said}");
    assert!(said.contains("sent.json"), "{said}");
}

#[tokio::test]
async fn the_log_of_the_messages_taken_is_not_a_shorter_list() {
    let (_alice, app, bob, _) = two_teams().await;
    let _ = &app;
    let path = spoil(&bob, "agent-messages/acme/web.taken.json");
    let (said, is_error) = tool(&as_agent(&bob, "web", "reviewer"), "my_messages", json!({})).await;
    assert!(is_error, "{said}");
    assert!(said.contains("web.taken.json"), "{said}");
    assert_eq!(std::fs::read_to_string(path).unwrap(), SPOILED);
}

#[tokio::test]
async fn the_copy_of_the_agent_messages_is_not_read_as_empty() {
    let (alice, _) = alice().await;
    spoil(&alice, "agent-messages/acme/copies.json");
    let error = copies_of(&alice.node, &id("acme"), &id("app")).unwrap_err();
    assert!(error.message.contains("copies.json"), "{error:?}");
    spoil(&alice, "agent-messages/acme/copies-dropped.json");
    let _ = std::fs::remove_file(alice.data_dir().join("agent-messages/acme/copies.json"));
    let error = copies_of(&alice.node, &id("acme"), &id("app")).unwrap_err();
    assert!(error.message.contains("copies-dropped.json"), "{error:?}");
}

#[tokio::test]
async fn a_conversation_that_cannot_be_read_is_not_taken_for_one_with_no_replies() {
    let (alice, _) = alice().await;
    assert!(replies_for(&alice.node).unwrap().is_empty());
    spoil(&alice, "conversations/acme/app.json");
    let error = replies_for(&alice.node).unwrap_err();
    assert!(error.message.contains("app.json"), "{error:?}");
}

#[tokio::test]
async fn marks_that_cannot_be_read_are_not_numbered_over() {
    let (alice, _) = alice().await;
    let path = spoil(&alice, "conversations/acme/app.marks.json");
    let error = store(&alice.node, &id("acme"), &id("app"), vec![]).unwrap_err();
    assert!(error.message.contains("app.marks.json"), "{error:?}");
    assert_eq!(
        std::fs::read_to_string(path).unwrap(),
        SPOILED,
        "the counter is not reset"
    );
    assert!(
        !alice
            .data_dir()
            .join("conversations/acme/app.json")
            .exists(),
        "no conversation was written beside it"
    );
}

fn finding() -> Value {
    json!({ "team": "app", "to": "author", "text": "Line 40 drops the error. Can you fix it?" })
}

fn half_a_minute(runnings: &[&Running]) {
    for running in runnings {
        running
            .clock
            .advance(agency_proto::clock::Duration::seconds(30));
    }
}

#[tokio::test]
async fn a_pass_that_tells_again_stops_at_a_sent_file_it_cannot_read() {
    let (_alice, _app, bob, _) = two_teams().await;
    let path = spoil(&bob, "agent-messages/acme/sent.json");
    let error = retell_due(&bob.node).await.unwrap_err();
    assert!(error.message.contains("sent.json"), "{error:?}");
    assert_eq!(std::fs::read_to_string(path).unwrap(), SPOILED);
}

/// A copy of a notice whose id was taken is told `duplicate` only when the record says the runtime took or refused
/// it: a record file that cannot be read says nothing, so the sender is not told its message is settled.
#[tokio::test]
async fn a_copy_of_a_notice_is_not_called_a_duplicate_while_the_taken_file_cannot_be_read() {
    let (alice, app, bob, _) = two_teams().await;
    app.lock().unwrap().refuses_agent_op = Some(agency_proto::runtime::RuntimeError {
        status: 503,
        message: "busy".into(),
    });
    let reviewer = as_agent(&bob, "web", "reviewer");
    let (said, is_error) = tool(&reviewer, "message_agent", finding()).await;
    assert!(!is_error, "{said}");
    app.lock().unwrap().refuses_agent_op = None;
    // The runtime refused for now, and the id is let go; here it is still taken, as while another copy is being handed over.
    let notice = bob
        .node
        .store()
        .agent_messages_sent(&id("acme"))
        .unwrap()
        .remove(0)
        .message
        .id;
    alice
        .node
        .store()
        .record_message_taken(&notice, &alice.node.now_text())
        .unwrap();
    let path = spoil(&alice, "agent-messages/acme/app.taken.json");
    half_a_minute(&[&alice, &bob]);

    let _ = retell_due(&bob.node).await.unwrap();

    let kept = bob.node.store().agent_messages_sent(&id("acme")).unwrap();
    assert_eq!(kept.len(), 1);
    assert_ne!(kept[0].state, SentState::Taken, "{:?}", kept[0]);
    assert!(
        app.lock().unwrap().agent_messages.is_empty(),
        "nothing was handed over"
    );
    assert_eq!(std::fs::read_to_string(path).unwrap(), SPOILED);
}

#[tokio::test]
async fn the_copy_for_the_root_is_not_kept_over_a_copy_file_that_cannot_be_read() {
    let (_alice, _app, bob, _) = two_teams().await;
    let path = spoil(&bob, "agent-messages/acme/copies.json");
    let (said, is_error) = tool(
        &as_agent(&bob, "web", "reviewer"),
        "message_agent",
        finding(),
    )
    .await;
    assert!(is_error, "{said}");
    assert!(said.contains("copies.json"), "{said}");
    assert_eq!(std::fs::read_to_string(path).unwrap(), SPOILED);
}

/// Past the cap a team's oldest copies are dropped and tallied: a tally file that cannot be read stops the write, and
/// is not counted from zero over.
#[tokio::test]
async fn the_tally_of_dropped_copies_is_not_counted_from_zero_over_a_file_that_cannot_be_read() {
    let (_alice, _app, bob, _) = two_teams().await;
    let reviewer = as_agent(&bob, "web", "reviewer");
    let (said, is_error) = tool(&reviewer, "message_agent", finding()).await;
    assert!(!is_error, "{said}");
    let one = bob
        .node
        .store()
        .agent_message_copies(&id("acme"))
        .unwrap()
        .remove(0);
    let full: Vec<_> = (0..agency_core::agent_messages::COPIES_PER_TEAM)
        .map(|number| {
            let mut copy = one.clone();
            copy.message.id = agency_proto::EnvelopeId::from_bytes({
                let mut bytes = [0u8; 16];
                bytes[..8].copy_from_slice(&(number as u64 + 1).to_be_bytes());
                bytes
            });
            copy
        })
        .collect();
    bob.node
        .store()
        .save_agent_message_copies(&id("acme"), &full)
        .unwrap();
    let path = spoil(&bob, "agent-messages/acme/copies-dropped.json");
    half_a_minute(&[&bob]);

    let (said, is_error) = tool(&reviewer, "message_agent", finding()).await;

    assert!(is_error, "{said}");
    assert!(said.contains("copies-dropped.json"), "{said}");
    assert_eq!(std::fs::read_to_string(path).unwrap(), SPOILED);
}

/// A signed read of a queued message is answered "not found" when the node holds none; a file that cannot be read is
/// no such answer, so the reader is not told its message is gone.
#[tokio::test]
async fn a_message_is_not_given_back_as_not_found_while_the_sent_file_cannot_be_read() {
    let (alice, _app, bob, _) = two_teams().await;
    let (said, is_error) = tool(
        &as_agent(&bob, "web", "reviewer"),
        "message_agent",
        finding(),
    )
    .await;
    assert!(!is_error, "{said}");
    let message = bob
        .node
        .store()
        .agent_messages_sent(&id("acme"))
        .unwrap()
        .remove(0)
        .message;
    spoil(&bob, "agent-messages/acme/sent.json");
    for running in [&alice, &bob] {
        running
            .clock
            .advance(agency_proto::clock::Duration::seconds(1));
    }
    let path = routes::agent_message(&id("acme"), &id("web"), &message.id);
    let auth = sign_request_for_peer(&alice.node, &id("acme"), &bob.url(), "GET", &path).unwrap();

    let error = read_back(&bob.node, &id("acme"), &id("web"), &message.id, &auth).unwrap_err();

    assert!(error.message.contains("sent.json"), "{error:?}");
}

#[tokio::test]
async fn a_conversation_that_cannot_be_read_is_not_an_empty_list_a_missing_entry_or_an_unread_count(
) {
    let (alice, _) = alice().await;
    spoil(&alice, "conversations/acme/app.json");

    let listed = conversation_list(&alice.node).await.unwrap_err();
    assert!(listed.message.contains("app.json"), "{listed:?}");
    let one = conversation(&alice.node, &id("acme"), &id("app"), "backend")
        .await
        .unwrap_err();
    assert!(one.message.contains("app.json"), "{one:?}");
    let marked = mark_read(&alice.node, &id("acme"), &id("app"), "backend", "m-1").unwrap_err();
    assert!(
        marked.message.contains("app.json"),
        "no such entry would be a lie: {marked:?}"
    );
}

#[tokio::test]
async fn read_marks_that_cannot_be_read_are_not_a_conversation_never_read() {
    let (alice, memory) = alice().await;
    memory.lock().unwrap().people = vec![agent("backend")];
    spoil(&alice, "conversations/acme/app.marks.json");

    let error = conversation(&alice.node, &id("acme"), &id("app"), "backend")
        .await
        .unwrap_err();

    assert!(error.message.contains("app.marks.json"), "{error:?}");
}
