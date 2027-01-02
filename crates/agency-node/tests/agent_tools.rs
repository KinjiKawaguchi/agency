//! An agent's tools (agency#1167): what `agency mcp` calls over loopback. Each tool works for the agent it names, a
//! request filed reaches the owner's inbox, and an agent never reads or answers another agent's requests or messages:
//! the node refuses before the team's runtime is run.
mod common;

use agency_core::conversations::{store, ConversationRecord, MessageState, RecordEntry};
use agency_node::mcp::{Agent, LoopbackNode, NodeCalls, Server};
use agency_proto::agent_tools::limits::HELD_ANSWERS;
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
            is_unconfirmed: false,
        },
        seq: 0,
        handed: None,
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

fn explained(context: Option<&str>) -> Value {
    let mut ask = json!({
        "kind": "question", "title": "Raise the sampling rate?",
        "explanation": {
            "summary": "Raise the sampling rate from 10% to 25%?",
            "background": {
                "about": "The count looks at a share of the sign-ups.",
                "whyNow": "The review is on 11/26.",
                "ifNobodyDecides": "It stays at 10%."
            },
            "parts": [
                { "type": "delta", "rows": [{ "label": "Spread", "from": "±8.0%", "to": "±3.2%", "effect": "better" }] },
                { "type": "caution", "text": "Two weeks of counts are redone." }
            ]
        }
    });
    if let Some(context) = context {
        ask["context"] = json!(context);
    }
    ask
}

#[tokio::test]
async fn a_request_with_an_explanation_reaches_the_owner_with_it_and_a_context_made_from_it() {
    let (alice, memory) = team().await;
    let (status, asked) = ask(&alice, "backend", explained(None)).await;
    assert_eq!(status, StatusCode::OK, "{asked}");
    let kept = memory.lock().unwrap().asked.clone();
    let request = &kept[0];
    assert_eq!(
        request.explanation.as_ref().unwrap().summary,
        "Raise the sampling rate from 10% to 25%?"
    );
    assert!(
        request
            .context
            .starts_with("Raise the sampling rate from 10% to 25%?\n"),
        "{}",
        request.context
    );
    assert!(request.context.contains("Two weeks of counts are redone."));
    let (_, view) = read(&alice, "/api/orgs/acme/teams/app/view").await;
    let ours = view["view"]["requests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["id"] == asked["id"])
        .unwrap();
    assert_eq!(ours["explanation"]["parts"][1]["type"], "caution");
    assert_eq!(
        serde_json::to_value(&kept[0].explanation).unwrap(),
        explained(None)["explanation"],
        "the runtime has what was checked, written out again"
    );

    let mut own = explained(Some("Raise the sampling rate from 10% to 25%? Plainly."));
    own["title"] = json!("Own context");
    let (status, said) = ask(&alice, "backend", own).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "a context that begins with the summary is kept: {said}"
    );
    let kept = memory.lock().unwrap().asked.clone();
    assert_eq!(
        kept[1].context,
        "Raise the sampling rate from 10% to 25%? Plainly."
    );
}

#[tokio::test]
async fn an_explanation_that_does_not_fit_is_refused_before_the_runtime_is_run() {
    let (alice, memory) = team().await;
    let (status, said) = ask(&alice, "backend", explained(Some("Another text."))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(
        said.to_string().contains("does not begin with the summary"),
        "{said}"
    );

    let mut unknown = explained(None);
    unknown["explanation"]["parts"][0]["type"] = json!("chart");
    let (status, said) = ask(&alice, "backend", unknown).await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "an unknown part is refused: {said}"
    );
    assert!(
        said.to_string().contains("caution"),
        "it names the types there are: {said}"
    );

    let mut short = explained(None);
    short["explanation"]["parts"][0] = json!({ "type": "delta" });
    let (status, _) = ask(&alice, "backend", short).await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "a part without its members"
    );

    let mut long = explained(None);
    long["explanation"]["summary"] = json!("x".repeat(301));
    let (status, said) = ask(&alice, "backend", long).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");

    let mut hidden = explained(None);
    hidden["explanation"]["parts"][1]["text"] = json!("right\u{202E}left");
    let (status, _) = ask(&alice, "backend", hidden).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "a hidden character");

    for (what, edit) in [
        (
            "a mistyped effect",
            Box::new(|ask: &mut Value| {
                ask["explanation"]["parts"][0]["rows"][0]["effect"] = json!("wrse")
            }) as Box<dyn Fn(&mut Value)>,
        ),
        (
            "a typo in an optional member",
            Box::new(|ask: &mut Value| ask["explanation"]["parts"][0]["titel"] = json!("A title")),
        ),
        (
            "a member no type has",
            Box::new(|ask: &mut Value| {
                ask["explanation"]["background"]["junk"] = json!("x".repeat(100_000))
            }),
        ),
        (
            "a member of the explanation itself",
            Box::new(|ask: &mut Value| ask["explanation"]["summery"] = json!("typo")),
        ),
    ] {
        let mut ask_with = explained(None);
        edit(&mut ask_with);
        let (status, said) = ask(&alice, "backend", ask_with).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{what}: {said}");
        assert!(
            said.to_string().contains("is not understood"),
            "{what}: {said}"
        );
    }

    let mut table = explained(None);
    table["explanation"]["parts"][0] = json!({
        "type": "table", "columns": ["", "A"], "rows": [["x"]]
    });
    let (status, _) = ask(&alice, "backend", table).await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "a row with fewer cells than columns"
    );
    assert!(
        memory.lock().unwrap().agent_calls.is_empty(),
        "the runtime was never run"
    );
}

/// An explanation with `page` as its page.
fn with_page(page: Value) -> Value {
    let mut ask = explained(None);
    ask["explanation"]["page"] = page;
    ask
}

#[tokio::test]
async fn a_request_with_a_page_at_its_bounds_reaches_the_runtime_with_its_fallback_in_context() {
    let (alice, memory) = team().await;
    // The page at its bound in characters of three bytes each: far beyond the Client API's 64 KiB.
    let html = "頁".repeat(agency_proto::page::limits::HTML);
    let fallback = "A chart of the spread at 10% and at 25%.";
    let (status, said) = ask(
        &alice,
        "backend",
        with_page(json!({ "html": html, "fallback": fallback })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let kept = memory.lock().unwrap().asked.clone();
    let page = kept[0].explanation.as_ref().unwrap().page.as_ref().unwrap();
    assert_eq!(page.html.chars().count(), agency_proto::page::limits::HTML);
    assert_eq!(
        kept[0].context.lines().take(2).collect::<Vec<_>>(),
        ["Raise the sampling rate from 10% to 25%?", fallback],
        "the summary, then the fallback"
    );
}

#[tokio::test]
async fn a_page_past_a_bound_is_refused_naming_the_bound_before_the_runtime_is_run() {
    let (alice, memory) = team().await;
    let limits = (
        agency_proto::page::limits::HTML,
        agency_proto::page::limits::FALLBACK,
    );
    for (page, refusal) in [
        (
            json!({ "html": "a".repeat(limits.0 + 1), "fallback": "A chart." }),
            "a request's page is longer than 200000 characters",
        ),
        (
            json!({ "html": "<p>x</p>", "fallback": "b".repeat(limits.1 + 1) }),
            "a page's fallback is longer than 2000 characters",
        ),
        (
            json!({ "html": "  ", "fallback": "A chart." }),
            "a request's page is empty",
        ),
        (
            json!({ "html": "<p>x</p>", "fallback": "A chart.", "libraries": [] }),
            "explanation.page.libraries is not understood",
        ),
    ] {
        let (status, said) = ask(&alice, "backend", with_page(page)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{refusal}: {said}");
        assert!(said.to_string().contains(refusal), "{refusal}: {said}");
    }
    assert!(
        memory.lock().unwrap().agent_calls.is_empty(),
        "the runtime was never run"
    );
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

/// A held reply of `participant` to `message`, as the node keeps one it read back.
fn held_reply(
    alice: &Running,
    n: usize,
    participant: &str,
    message: &EnvelopeId,
) -> ConversationRecord {
    ConversationRecord {
        member: common::id("alice"),
        participant: participant.into(),
        at: alice.node.now_text(),
        taken_at: alice.node.now_text(),
        entry: RecordEntry::Held {
            id: format!("h-{n}"),
            in_reply_to: vec![message.clone()],
        },
        seq: 0,
        handed: None,
    }
}

async fn is_answered(alice: &Running, message: &EnvelopeId) -> Value {
    let (_, inbox) = read(alice, &format!("{TOOLS}/backend/requests")).await;
    let found = inbox["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["id"] == message.as_str())
        .unwrap_or_else(|| panic!("{inbox}"))
        .clone();
    found["isAnswered"].clone()
}

#[tokio::test]
async fn a_message_takes_answers_while_its_answers_were_held_up_to_the_most_held() {
    let (alice, memory) = team().await;
    let (message, record) = delivered(&alice, 1, "backend");
    store(&alice.node, &id("acme"), &id("app"), vec![record.clone()]).unwrap();
    memory.lock().unwrap().holds_talk_replies = true;
    let answer = json!({ "inReplyTo": message.as_str(), "text": "sk-not-a-real-key" });
    for n in 0..HELD_ANSWERS {
        let (status, said) = send(&alice, "backend", "talk-reply", answer.clone()).await;
        assert_eq!(
            (status, said),
            (StatusCode::OK, json!({ "held": true })),
            "answer {n}"
        );
    }
    let (status, said) = send(&alice, "backend", "talk-reply", answer.clone()).await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    assert!(
        said["error"].as_str().unwrap().contains("held answers"),
        "{said}"
    );
    assert_eq!(
        memory.lock().unwrap().talk_replies.len(),
        HELD_ANSWERS,
        "the node stops before the runtime, before it read the held answers back"
    );

    // What the node read back counts the same way, and shows the agent whether it may answer.
    let (other, record) = delivered(&alice, 2, "backend");
    let mut records = vec![record];
    for n in 1..HELD_ANSWERS {
        records.push(held_reply(&alice, n, "backend", &other));
    }
    // `store` keeps the records it is given, in place of those kept.
    store(&alice.node, &id("acme"), &id("app"), records.clone()).unwrap();
    assert_eq!(
        is_answered(&alice, &other).await,
        false,
        "held answers are no answer"
    );
    records.push(held_reply(&alice, HELD_ANSWERS, "backend", &other));
    store(&alice.node, &id("acme"), &id("app"), records).unwrap();
    assert_eq!(is_answered(&alice, &other).await, true, "it takes no more");
    let runs = memory.lock().unwrap().talk_replies.len();
    let again = json!({ "inReplyTo": other.as_str(), "text": "Once more." });
    let (status, _) = send(&alice, "backend", "talk-reply", again).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(memory.lock().unwrap().talk_replies.len(), runs);
}

#[tokio::test]
async fn a_message_a_reply_answered_takes_no_other_answer() {
    let (alice, memory) = team().await;
    let (message, record) = delivered(&alice, 1, "backend");
    let reply = ConversationRecord {
        entry: RecordEntry::Reply {
            id: "r-1".into(),
            text: "Yes.".into(),
            in_reply_to: vec![message.clone()],
        },
        ..held_reply(&alice, 1, "backend", &message)
    };
    store(&alice.node, &id("acme"), &id("app"), vec![record, reply]).unwrap();
    assert_eq!(is_answered(&alice, &message).await, true);
    let answer = json!({ "inReplyTo": message.as_str(), "text": "And also." });
    let (status, said) = send(&alice, "backend", "talk-reply", answer).await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    assert!(
        memory.lock().unwrap().agent_calls.is_empty(),
        "the runtime was never run"
    );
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

/// A runtime that was not answering in time (the machine it runs on stalls) is told to the agent in the node's own words,
/// which say how long the node waited and that the request may still be taken; any other runtime's 503 is still "cannot take it
/// now", with nothing of what the runtime said.
#[tokio::test]
async fn a_stalled_runtime_is_told_plainly_and_any_other_503_is_not() {
    let (alice, memory) = team().await;
    let plain = "the team runtime did not answer within 20 seconds, nor again within 10 seconds after a wait of 2 seconds: the machine the team runs on is busy, and the request may still be taken; look at what the team has before you do it again, so that it is not done twice";
    memory.lock().unwrap().refuses_agent_op = Some(RuntimeError {
        status: 503,
        message: plain.into(),
    });
    let (status, said) = ask(&alice, "backend", question("Q")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{said}");
    assert_eq!(said["error"], plain);

    memory.lock().unwrap().refuses_agent_op = Some(RuntimeError {
        status: 503,
        message: "cannot start the team runtime: /secret/path".into(),
    });
    let (status, said) = ask(&alice, "backend", question("Q")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let said = said["error"].as_str().unwrap();
    assert!(
        said.contains("cannot take it now") && !said.contains("/secret/path"),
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
        (429, StatusCode::TOO_MANY_REQUESTS),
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

#[tokio::test]
async fn an_agent_whose_requests_wait_at_the_limit_is_refused_before_the_runtime_is_run() {
    let (alice, memory) = team().await;
    let limit = agency_proto::agent_tools::limits::WAITING_REQUESTS;
    for n in 0..limit {
        let (status, asked) = ask(&alice, "backend", question(&format!("Question {n}"))).await;
        assert_eq!(status, StatusCode::OK, "{asked}");
    }
    let (status, said) = ask(&alice, "backend", question("One more")).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{said}");
    assert_eq!(memory.lock().unwrap().agent_calls.len(), limit);

    let (status, asked) = ask(&alice, "frontend", question("Frontend's own")).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "another agent's requests count apart: {asked}"
    );
}

#[tokio::test]
async fn an_agent_whose_talk_with_is_not_its_name_reads_and_answers_its_messages() {
    let (alice, memory) = team().await;
    let target = "m-0a1b2c3d4e5f";
    let mut renamed = agent("back.end");
    renamed.talk_with = Some(target.into());
    memory.lock().unwrap().people = vec![renamed, agent("frontend")];
    let (to_it, one) = delivered(&alice, 1, target);
    store(&alice.node, &id("acme"), &id("app"), vec![one]).unwrap();

    let (status, inbox) = read(&alice, &format!("{TOOLS}/back.end/requests")).await;
    assert_eq!(status, StatusCode::OK, "{inbox}");
    let messages = inbox["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert_eq!(messages[0]["id"], to_it.as_str());

    let answer = json!({ "inReplyTo": to_it.as_str(), "text": "Yes." });
    let (status, said) = send(&alice, "back.end", "talk-reply", answer.clone()).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (status, _) = send(&alice, "frontend", "talk-reply", answer).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn an_agent_with_no_talk_with_reads_no_message_and_answers_none_even_one_filed_under_its_name(
) {
    let (alice, memory) = team().await;
    let mut silent = agent("backend");
    silent.talk_with = None;
    memory.lock().unwrap().people = vec![silent, agent("frontend")];
    let (to_it, one) = delivered(&alice, 1, "backend");
    store(&alice.node, &id("acme"), &id("app"), vec![one]).unwrap();

    let (status, inbox) = read(&alice, &format!("{TOOLS}/backend/requests")).await;
    assert_eq!(status, StatusCode::OK, "{inbox}");
    assert_eq!(inbox["messages"], json!([]), "{inbox}");
    let answer = json!({ "inReplyTo": to_it.as_str(), "text": "Yes." });
    let (status, said) = send(&alice, "backend", "talk-reply", answer).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{said}");
}

/// The owner answers `request` as the harness takes it: an answer, with `choice` or without.
async fn answered(memory: &Memory, request: &str, text: &str, choice: Option<&str>) {
    use agency_core::ports::TeamRuntime;
    let team = agency_core::config::HostedTeam::new(
        id("acme"),
        id("app"),
        id("alice"),
        agency_core::config::RuntimeCommand::of(vec!["/nonexistent".into()]),
    );
    let decision = agency_proto::RuntimeDecision {
        kind: agency_proto::EnvelopeKind::Answer,
        target: request.into(),
        by: id("alice"),
        by_participant: Some("owner".into()),
        on_behalf_of: None,
        payload: agency_proto::Payload {
            text: text.into(),
            choice: choice.map(str::to_owned),
            seen: None,
        },
    };
    agency_adapters::memory::MemoryRuntime(memory.clone())
        .decide(&team, decision)
        .await
        .unwrap();
}

/// What `my_requests` says of `request`, if it lists it.
async fn listed(alice: &Running, name: &str, request: &str) -> Option<Value> {
    let (_, inbox) = read(alice, &format!("{TOOLS}/{name}/requests")).await;
    inbox["requests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["id"] == request)
        .cloned()
}

async fn in_owners_view(alice: &Running, request: &str) -> bool {
    let (_, view) = read(alice, "/api/orgs/acme/teams/app/view").await;
    view["view"]["requests"]
        .as_array()
        .unwrap()
        .iter()
        .any(|one| one["id"] == request)
}

#[tokio::test]
async fn an_answered_request_stays_the_agents_and_leaves_the_owners_inbox_until_the_agent_replies()
{
    let (alice, memory) = team().await;
    let (_, asked) = ask(&alice, "backend", question("May I merge?")).await;
    let request = asked["id"].as_str().unwrap().to_owned();
    assert!(in_owners_view(&alice, &request).await);

    answered(&memory, &request, "Which branch?", None).await;
    let mine = listed(&alice, "backend", &request)
        .await
        .expect("still the agent's");
    assert_eq!(mine["waiting"], "team");
    assert_eq!(mine["thread"][0]["text"], "Which branch?");
    assert!(
        !in_owners_view(&alice, &request).await,
        "the turn is the team's: not in the owner's inbox"
    );

    let (status, said) = send(
        &alice,
        "backend",
        "reply",
        json!({ "request": request, "text": "main." }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "a reply on the team's turn: {said}");
    assert_eq!(
        listed(&alice, "backend", &request).await.unwrap()["waiting"],
        "owner"
    );
    assert!(in_owners_view(&alice, &request).await, "back in the inbox");
}

#[tokio::test]
async fn a_comment_on_a_proposal_moves_the_turn_and_does_not_close_it() {
    let (alice, memory) = team().await;
    let proposal = json!({
        "kind": "proposal", "title": "Which store?",
        "options": [{ "key": "a", "text": "SQLite" }, { "key": "b", "text": "Files" }]
    });
    let (_, asked) = ask(&alice, "backend", proposal).await;
    let request = asked["id"].as_str().unwrap().to_owned();
    answered(&memory, &request, "What about backups?", None).await;
    let mine = listed(&alice, "backend", &request).await.expect("open");
    assert_eq!(mine["waiting"], "team");
    assert_eq!(mine["kind"], "proposal");
    assert!(mine["thread"][0].get("choice").is_none(), "{mine}");
}

#[tokio::test]
async fn only_requests_that_wait_for_an_answer_count_toward_the_limit() {
    let (alice, memory) = team().await;
    let limit = agency_proto::agent_tools::limits::WAITING_REQUESTS;
    let mut first = String::new();
    for n in 0..limit {
        let (_, asked) = ask(&alice, "backend", question(&format!("Question {n}"))).await;
        if n == 0 {
            first = asked["id"].as_str().unwrap().to_owned();
        }
    }
    let (status, _) = ask(&alice, "backend", question("One more")).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    answered(&memory, &first, "Yes.", None).await;
    let (status, said) = ask(&alice, "backend", question("One more")).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "an answered request waits no more: {said}"
    );
}

fn closes(memory: &Memory) -> usize {
    let state = memory.lock().unwrap();
    state
        .agent_calls
        .iter()
        .filter(|(op, _)| op == "close")
        .count()
}

#[tokio::test]
async fn an_agent_closes_its_answered_request_and_it_leaves_my_requests() {
    let (alice, memory) = team().await;
    let (_, asked) = ask(&alice, "backend", question("May I merge?")).await;
    let request = asked["id"].as_str().unwrap().to_owned();
    answered(&memory, &request, "Yes.", None).await;
    let closing = json!({ "request": request, "note": "Merged as #12." });
    let (status, said) = send(&alice, "backend", "close", closing).await;
    assert_eq!((status, said), (StatusCode::OK, json!({})));
    assert!(
        listed(&alice, "backend", &request).await.is_none(),
        "closed"
    );
    assert_eq!(closes(&memory), 1);
}

#[tokio::test]
async fn an_agent_closes_none_of_anothers_requests_and_none_that_still_waits() {
    let (alice, memory) = team().await;
    let (_, theirs) = ask(&alice, "frontend", question("Theirs")).await;
    answered(&memory, theirs["id"].as_str().unwrap(), "Yes.", None).await;
    let (status, _) = send(
        &alice,
        "backend",
        "close",
        json!({ "request": theirs["id"] }),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(
        closes(&memory),
        0,
        "the runtime was never run for another's request"
    );

    let (_, mine) = ask(&alice, "backend", question("Mine")).await;
    let (status, said) = send(&alice, "backend", "close", json!({ "request": mine["id"] })).await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "it still waits for the owner: {said}"
    );
    let (status, _) = send(&alice, "backend", "close", json!({ "request": "r-404" })).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let bell = json!({ "request": mine["id"], "note": "ring\u{7}" });
    let (status, _) = send(&alice, "backend", "close", bell).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        closes(&memory),
        1,
        "only the request that waits reached the runtime"
    );
}

#[tokio::test]
async fn an_inbox_and_a_reply_stop_at_a_conversation_that_cannot_be_read() {
    let (alice, _memory) = team().await;
    let path = alice.data_dir().join("conversations/acme/app.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "{ not json").unwrap();

    let (status, said) = read(&alice, &format!("{TOOLS}/backend/requests")).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{said}");
    let reply = json!({ "inReplyTo": EnvelopeId::from_bytes([1; 16]).as_str(), "text": "Yes." });
    let (status, said) = send(&alice, "backend", "talk-reply", reply).await;
    assert_eq!(
        status,
        StatusCode::INTERNAL_SERVER_ERROR,
        "no such message would be a lie: {said}"
    );
    assert_eq!(std::fs::read_to_string(path).unwrap(), "{ not json");
}
