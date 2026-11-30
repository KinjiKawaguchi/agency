//! An agent's tools (agency#1167): what `agency mcp` calls over loopback. Each tool works for the agent it names, a
//! request filed reaches the owner's inbox, and an agent never reads or answers another agent's requests or messages:
//! the node refuses before the team's runtime is run.
mod common;

use agency_core::conversations::{store, ConversationRecord, MessageState, RecordEntry};
use agency_node::mcp::{Agent, LoopbackNode, NodeCalls, Server};
use agency_proto::runtime::RuntimeError;
use agency_proto::EnvelopeId;
use common::talk::{agent, Memory};
use common::{alice, body, id, post, Running, TOKEN};
use reqwest::StatusCode;
use serde_json::{json, Value};

const TOOLS: &str = "/api/orgs/acme/teams/app/agents";

/// alice's node, whose team acme/app has the agents `backend` and `frontend`.
async fn team() -> (Running, Memory) {
    let (alice, memory) = alice().await;
    memory.lock().unwrap().people = vec![agent("backend"), agent("frontend")];
    (alice, memory)
}

async fn ask(alice: &Running, name: &str, ask: Value) -> (StatusCode, Value) {
    body(
        post(alice, &format!("{TOOLS}/{name}/ask"), &ask)
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await
}

async fn read(alice: &Running, path: &str) -> (StatusCode, Value) {
    let url = format!("{}{path}", alice.url());
    body(reqwest::get(url).await.unwrap()).await
}

async fn send(alice: &Running, name: &str, tool: &str, sent: Value) -> (StatusCode, Value) {
    body(
        post(alice, &format!("{TOOLS}/{name}/{tool}"), &sent)
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await
}

fn question(title: &str) -> Value {
    json!({ "kind": "question", "title": title, "context": "Why it matters." })
}

/// A message `member` wrote to `participant`, which the agent's session has.
fn delivered(alice: &Running, byte: u8, participant: &str) -> (EnvelopeId, ConversationRecord) {
    let id = EnvelopeId::from_bytes([byte; 16]);
    let record = ConversationRecord {
        member: common::id("alice"),
        participant: participant.into(),
        at: alice.node.now_text(),
        taken_at: alice.node.now_text(),
        entry: RecordEntry::Message {
            id: id.clone(),
            text: format!("A word for {participant}"),
            state: MessageState::Delivered,
            reason: None,
        },
        seq: 0,
    };
    (id, record)
}

#[tokio::test]
async fn a_request_an_agent_files_reaches_the_owners_inbox_with_its_document() {
    let (alice, memory) = team().await;
    let (status, asked) = ask(&alice, "backend", question("May I merge?")).await;
    assert_eq!(status, StatusCode::OK, "{asked}");
    let filed = asked["id"].as_str().unwrap().to_owned();

    let (status, view) = read(&alice, "/api/orgs/acme/teams/app/view").await;
    assert_eq!(status, StatusCode::OK);
    let requests = view["view"]["requests"].as_array().unwrap();
    let ours = requests
        .iter()
        .find(|one| one["id"] == filed.as_str())
        .unwrap();
    assert_eq!(ours["title"], "May I merge?");
    assert_eq!(ours["from"], "backend");

    // A document of 40,000 characters, more bytes than the Client API's usual body limit.
    let proposal = json!({
        "kind": "proposal", "title": "Which store?", "document": "設".repeat(40_000),
        "options": [{ "key": "a", "text": "SQLite", "isRecommended": true }, { "key": "b", "text": "Files" }],
        "issue": "agency#1167", "blocks": ["frontend"]
    });
    let (status, answer) = ask(&alice, "backend", proposal).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let kept = memory.lock().unwrap().asked.clone();
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[1].document.as_ref().unwrap().chars().count(), 40_000);
    assert_eq!(kept[1].issue.as_deref(), Some("agency#1167"));
}

#[tokio::test]
async fn an_agent_reads_only_its_own_requests_and_the_messages_written_to_it() {
    let (alice, _) = team().await;
    ask(&alice, "backend", question("Backend's")).await;
    ask(&alice, "frontend", question("Frontend's")).await;
    let (to_backend, one) = delivered(&alice, 1, "backend");
    let (_, other) = delivered(&alice, 2, "frontend");
    store(&alice.node, &id("acme"), &id("app"), vec![one, other]).unwrap();

    let (status, inbox) = read(&alice, &format!("{TOOLS}/backend/requests")).await;
    assert_eq!(status, StatusCode::OK, "{inbox}");
    let titles: Vec<&str> = inbox["requests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["Backend's"]);
    let messages = inbox["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert_eq!(messages[0]["id"], to_backend.as_str());
    assert_eq!(messages[0]["isAnswered"], false);
}

#[tokio::test]
async fn an_agent_replies_in_its_own_thread_and_never_in_anothers() {
    let (alice, memory) = team().await;
    let (_, mine) = ask(&alice, "backend", question("Mine")).await;
    let (_, theirs) = ask(&alice, "frontend", question("Theirs")).await;
    let (mine, theirs) = (mine["id"].clone(), theirs["id"].clone());

    let (status, _) = send(
        &alice,
        "backend",
        "reply",
        json!({ "request": mine, "text": "Done." }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, said) = send(
        &alice,
        "backend",
        "reply",
        json!({ "request": theirs, "text": "Mine now." }),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{said}");
    let (status, _) = send(
        &alice,
        "backend",
        "reply",
        json!({ "request": "r-404", "text": "?" }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let state = memory.lock().unwrap();
    let replies = state
        .agent_calls
        .iter()
        .filter(|(op, _)| op == "reply")
        .count();
    assert_eq!(
        replies, 1,
        "the runtime was run for the agent's own request only"
    );
    let thread_of = |id: &Value| {
        let request = state
            .asked
            .iter()
            .find(|one| one.id == id.as_str().unwrap())
            .unwrap();
        request.thread.clone().unwrap_or_default()
    };
    assert_eq!(thread_of(&mine).len(), 1);
    assert!(
        thread_of(&theirs).is_empty(),
        "the runtime was never run for it"
    );
}

#[tokio::test]
async fn an_agent_answers_a_message_written_to_it_and_never_one_written_to_another() {
    let (alice, memory) = team().await;
    let (to_backend, one) = delivered(&alice, 1, "backend");
    let (to_frontend, other) = delivered(&alice, 2, "frontend");
    store(&alice.node, &id("acme"), &id("app"), vec![one, other]).unwrap();

    let answer = |message: &EnvelopeId| json!({ "inReplyTo": message.as_str(), "text": "Yes." });
    let (status, said) = send(&alice, "backend", "talk-reply", answer(&to_backend)).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said, json!({}));
    let (status, _) = send(&alice, "backend", "talk-reply", answer(&to_frontend)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let unknown = EnvelopeId::from_bytes([9; 16]);
    let (status, _) = send(&alice, "backend", "talk-reply", answer(&unknown)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let runs = memory.lock().unwrap().agent_calls.len();
    assert_eq!(
        runs, 1,
        "the runtime was run for the agent's own message only"
    );
    let taken = memory.lock().unwrap().talk_replies.clone();
    assert_eq!(
        taken,
        [(to_backend.clone(), "backend".to_owned(), "Yes.".to_owned())]
    );

    memory.lock().unwrap().holds_talk_replies = true;
    let (_, said) = send(&alice, "backend", "talk-reply", answer(&to_backend)).await;
    assert_eq!(said, json!({ "held": true }));
}

#[tokio::test]
async fn a_name_that_is_no_agent_of_the_team_and_a_malformed_request_run_no_runtime() {
    let (alice, memory) = team().await;
    let (status, _) = ask(&alice, "owner", question("As the owner")).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "a reserved name");
    let (status, _) = ask(&alice, "ghost", question("Boo")).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "no participant");
    let (status, _) = body(
        post(
            &alice,
            "/api/orgs/acme/teams/web/agents/backend/ask",
            &question("Elsewhere"),
        )
        .header("x-agency-token", TOKEN)
        .send()
        .await
        .unwrap(),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "a team this node does not run"
    );
    let one_option = json!({ "kind": "proposal", "title": "Only one?", "options": [{ "key": "a", "text": "A" }] });
    let (status, said) = ask(&alice, "backend", one_option).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    let (status, _) = ask(&alice, "backend", question("right\u{202E}left")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        memory.lock().unwrap().agent_calls.is_empty(),
        "the runtime was never run"
    );
}

#[tokio::test]
async fn a_runtimes_refusal_reaches_the_agent_and_a_failure_says_nothing_of_the_runtime() {
    let (alice, memory) = team().await;
    memory.lock().unwrap().takes_no_agent_ops = true;
    let (status, said) = ask(&alice, "backend", question("Q")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .contains("does not take ask yet"),
        "{said}"
    );

    let refusal = |status: u16| RuntimeError {
        status,
        message: format!("refused with {status}"),
    };
    {
        let mut state = memory.lock().unwrap();
        state.takes_no_agent_ops = false;
        state.refuses_agent_op = Some(refusal(409));
    }
    let (status, said) = ask(&alice, "backend", question("Q")).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(said["error"], "refused with 409");

    memory.lock().unwrap().refuses_agent_op = Some(refusal(500));
    let (status, said) = ask(&alice, "backend", question("Q")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(
        !said["error"].as_str().unwrap().contains("refused with"),
        "{said}"
    );
}

#[tokio::test]
async fn the_directory_is_read_for_an_agent_of_the_team() {
    let (alice, _) = team().await;
    let (status, directory) = read(&alice, &format!("{TOOLS}/backend/directory")).await;
    assert_eq!(status, StatusCode::OK, "{directory}");
    assert_eq!(directory["org"], "acme");
    let (status, _) = read(&alice, &format!("{TOOLS}/ghost/directory")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// What an agent's runtime does through `agency mcp`: it asks the owner with `ask_owner`, then reads the request in
/// `my_requests`, over loopback to the running node.
#[tokio::test]
async fn through_mcp_an_agent_asks_the_owner_and_reads_its_request() {
    let (alice, _) = team().await;
    let agent = Agent {
        org: id("acme"),
        team: id("app"),
        name: "backend".into(),
    };
    let server = Server::new(agent, LoopbackNode::new(alice.url()).unwrap());
    let call = |tool: &str, arguments: Value| json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": arguments } });
    let answer = server
        .handle(call("ask_owner", json!({ "title": "May I deploy?" })))
        .await
        .unwrap();
    assert_eq!(answer["result"]["isError"], false, "{answer}");
    let answer = server.handle(call("my_requests", json!({}))).await.unwrap();
    let text = answer["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("May I deploy?"), "{text}");
}

/// A message to `participant` in the state `state`, as `delivered` makes one that its session has.
fn message_in(
    alice: &Running,
    byte: u8,
    participant: &str,
    state: MessageState,
) -> (EnvelopeId, ConversationRecord) {
    let (id, mut record) = delivered(alice, byte, participant);
    if let RecordEntry::Message { state: kept, .. } = &mut record.entry {
        *kept = state;
    }
    (id, record)
}

#[tokio::test]
async fn an_agent_reads_only_the_messages_its_session_has() {
    let (alice, _) = team().await;
    let (held, queued) = message_in(&alice, 1, "backend", MessageState::Queued);
    let (_, expired) = message_in(&alice, 2, "backend", MessageState::Expired);
    let (_, refused) = message_in(&alice, 3, "backend", MessageState::Refused);
    let (taken, delivered) = message_in(&alice, 4, "backend", MessageState::Delivered);
    store(
        &alice.node,
        &id("acme"),
        &id("app"),
        vec![queued, expired, refused, delivered],
    )
    .unwrap();
    let (status, inbox) = read(&alice, &format!("{TOOLS}/backend/requests")).await;
    assert_eq!(status, StatusCode::OK, "{inbox}");
    let ids: Vec<&str> = inbox["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [taken.as_str()],
        "{held:?} is queued, and the rest never arrived"
    );
}

#[tokio::test]
async fn a_runtimes_refusal_keeps_its_status_when_it_is_the_agents_to_fix_and_hides_the_rest() {
    let (alice, memory) = team().await;
    for (from_runtime, expected) in [
        (400, StatusCode::BAD_REQUEST),
        (403, StatusCode::FORBIDDEN),
        (404, StatusCode::NOT_FOUND),
        (409, StatusCode::CONFLICT),
        (422, StatusCode::SERVICE_UNAVAILABLE),
        (429, StatusCode::SERVICE_UNAVAILABLE),
        (500, StatusCode::SERVICE_UNAVAILABLE),
        (502, StatusCode::SERVICE_UNAVAILABLE),
    ] {
        memory.lock().unwrap().refuses_agent_op = Some(RuntimeError {
            status: from_runtime,
            message: format!("refused with {from_runtime}"),
        });
        let (status, said) = ask(&alice, "backend", question("Q")).await;
        assert_eq!(status, expected, "the runtime said {from_runtime}: {said}");
    }
}

/// A write that the runtime refused with a 403 is not sent again: only the node's own refusal of the write token
/// is, since that one never reached the runtime.
#[tokio::test]
async fn a_403_of_the_runtime_is_not_a_stale_token_and_the_write_is_not_sent_again() {
    let (alice, memory) = team().await;
    memory.lock().unwrap().refuses_agent_op = Some(RuntimeError {
        status: 403,
        message: "not yours".into(),
    });
    let node = LoopbackNode::new(alice.url()).unwrap();
    let answer = node
        .post(&format!("{TOOLS}/backend/ask"), question("Q"))
        .await
        .unwrap();
    assert_eq!(answer.status, 403);
    assert_eq!(answer.body["error"], "not yours");
    assert_eq!(
        memory.lock().unwrap().agent_calls.len(),
        1,
        "the runtime was run once"
    );
}
