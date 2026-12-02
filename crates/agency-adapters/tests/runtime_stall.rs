//! An agent's write when the machine the team runtime runs on stalls (agency#1502): the run that is not answered in time
//! may have been taken all the same, so it is not run again blind. After a wait the node looks at what the runtime has,
//! and runs it once more only when the write is not there; the agent is told plainly that the machine is busy and whether
//! the write was taken.
mod common;

use agency_adapters::runtime::{CommandRuntime, StallPolicy};
use agency_core::ports::TeamRuntime;
use agency_proto::agent_tools::{AgentClose, AgentReply, AgentTalkReply, Ask};
use agency_proto::EnvelopeId;
use common::*;
use serde_json::{json, Value};
use std::time::Duration;

/// The runtime stalls past 0.3 s; the node looks after 0.1 s, for at most 0.3 s, and runs once more for 0.6 s.
fn quick() -> CommandRuntime {
    CommandRuntime::default().stalling(StallPolicy {
        first: Duration::from_millis(300),
        wait: Duration::from_millis(100),
        look: Duration::from_millis(300),
        again: Duration::from_millis(600),
    })
}

fn agent_ops() -> Fake {
    let fake = Fake::new();
    fake.answer(
        "describe",
        r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide","ask","reply","close","talkReply","conversation","message"],"label":"App"}}"#,
        0,
    );
    fake.answer("ask", r#"{"result":{"id":"r-9"}}"#, 0);
    fake.answer("reply", r#"{"result":{}}"#, 0);
    fake.answer("close", r#"{"result":{}}"#, 0);
    fake.answer("talkReply", r#"{"result":{"held":false}}"#, 0);
    fake
}

fn question() -> Ask {
    serde_json::from_value(
        json!({ "kind": "question", "title": "May I merge?", "context": "CI is green." }),
    )
    .unwrap()
}

fn now() -> String {
    agency_proto::clock::format(agency_proto::clock::OffsetDateTime::now_utc())
}

/// The sample's view with `edit` applied to it.
fn view_with(edit: impl FnOnce(&mut Value)) -> String {
    let mut view: Value = serde_json::from_str(SAMPLE).unwrap();
    edit(&mut view);
    format!(r#"{{"result":{view}}}"#)
}

/// A request of the sample's first, as the agent's ask would have filed it just now.
fn filed_by_the_ask(view: &mut Value) {
    let mut filed = view["requests"][0].clone();
    filed["id"] = json!("r-late");
    filed["from"] = json!("backend");
    filed["title"] = json!("May I merge?");
    filed["context"] = json!("CI is green.");
    filed["createdAt"] = json!(now());
    filed["thread"] = json!([]);
    view["requests"].as_array_mut().unwrap().push(filed);
}

#[tokio::test]
async fn an_ask_that_stalls_once_is_taken_on_the_second_run_and_never_twice() {
    let fake = agent_ops();
    fake.delay_once("ask", "2");
    let asked = quick()
        .ask(&fake.team("app"), "backend", question())
        .await
        .unwrap();
    assert_eq!(asked.id, "r-9");
    assert_eq!(fake.started("ask"), 2, "the stalled run and the second");
    assert_eq!(
        fake.finished("ask"),
        1,
        "the stalled one was killed before it took the ask: it is filed once"
    );
}

#[tokio::test]
async fn an_ask_that_was_taken_late_is_found_in_the_view_and_not_run_again() {
    let fake = agent_ops();
    fake.delay_once("ask", "2");
    fake.answer("view", &view_with(filed_by_the_ask), 0);
    let asked = quick()
        .ask(&fake.team("app"), "backend", question())
        .await
        .unwrap();
    assert_eq!(asked.id, "r-late", "the request the first run filed");
    assert_eq!(
        fake.started("ask"),
        1,
        "it was not run again, so it is not filed twice"
    );
}

#[tokio::test]
async fn an_old_request_of_the_same_words_is_not_the_ask() {
    let fake = agent_ops();
    fake.delay_once("ask", "2");
    // The same request, filed an hour ago: it does not stand for this ask.
    fake.answer(
        "view",
        &view_with(|view| {
            filed_by_the_ask(view);
            let last = view["requests"].as_array().unwrap().len() - 1;
            view["requests"][last]["createdAt"] = json!("2020-01-01T00:00:00Z");
        }),
        0,
    );
    let asked = quick()
        .ask(&fake.team("app"), "backend", question())
        .await
        .unwrap();
    assert_eq!(asked.id, "r-9");
    assert_eq!(fake.started("ask"), 2);
}

#[tokio::test]
async fn a_machine_that_stays_busy_is_said_plainly_with_the_waits_and_that_the_request_was_not_taken(
) {
    let fake = agent_ops();
    fake.delay("ask", "5");
    let error = quick()
        .ask(&fake.team("app"), "backend", question())
        .await
        .unwrap_err();
    assert!(error.is_stall(), "{error:?}");
    for said in [
        "did not answer within 0.3 seconds",
        "nor again within 0.6 seconds after a wait of 0.1 seconds",
        "the machine the team runs on is busy",
        "the request was not taken",
    ] {
        assert!(error.message.contains(said), "{said}: {}", error.message);
    }
    assert_eq!(fake.finished("ask"), 0, "none was taken");
}

#[tokio::test]
async fn a_view_that_cannot_be_read_says_it_is_not_known_whether_the_write_was_taken() {
    let fake = agent_ops();
    fake.delay("ask", "5");
    fake.delay("view", "5");
    // The kept description is read first, so the view is not served from memory.
    let error = quick()
        .ask(&fake.team("app"), "backend", question())
        .await
        .unwrap_err();
    assert!(error.is_stall(), "{error:?}");
    assert!(
        error
            .message
            .contains("could not say whether it took the request"),
        "{}",
        error.message
    );
    assert!(
        !error.message.contains("was not taken"),
        "{}",
        error.message
    );
    assert_eq!(
        fake.started("ask"),
        1,
        "not run again when it may have been taken"
    );
}

#[tokio::test]
async fn a_reply_taken_late_is_found_in_the_thread_and_a_close_in_the_request_leaving_the_view() {
    let fake = agent_ops();
    fake.delay_once("reply", "2");
    fake.answer(
        "view",
        &view_with(|view| {
            view["requests"][0]["thread"]
                .as_array_mut()
                .unwrap()
                .push(json!({
                    "from": "backend", "text": "Done.", "at": now()
                }));
        }),
        0,
    );
    let reply = AgentReply {
        request: "r-20261124-110000-a1b2".into(),
        text: "Done.".into(),
    };
    quick()
        .reply(&fake.team("app"), "backend", reply)
        .await
        .unwrap();
    assert_eq!(
        fake.started("reply"),
        1,
        "found in the thread, not run again"
    );

    // A close: the request is gone from the view, so the first run closed it.
    fake.delay_once("close", "2");
    fake.answer(
        "view",
        &view_with(|view| {
            view["requests"].as_array_mut().unwrap().remove(0);
        }),
        0,
    );
    let close = AgentClose {
        request: "r-20261124-110000-a1b2".into(),
        note: None,
    };
    quick()
        .close(&fake.team("app"), "backend", close.clone())
        .await
        .unwrap();
    assert_eq!(fake.started("close"), 1);

    // And when the request is still there, the close is run once more.
    fake.delay_once("close", "2");
    fake.answer("view", &format!(r#"{{"result":{SAMPLE}}}"#), 0);
    quick()
        .close(&fake.team("app"), "backend", close)
        .await
        .unwrap();
    assert_eq!(fake.started("close"), 3, "one more, after two earlier");
    assert_eq!(fake.finished("close"), 1);
}

fn feed(entries: Value) -> String {
    format!(
        r#"{{"result":{{"org":"acme","team":"app","entries":{entries},"cursor":"c-1","truncated":false}}}}"#
    )
}

#[tokio::test]
async fn a_reply_to_a_message_is_found_in_the_conversation_and_otherwise_run_once_more() {
    let fake = agent_ops();
    let message = EnvelopeId::from_bytes([7; 16]);
    let reply = || AgentTalkReply {
        in_reply_to: message.clone(),
        text: "On it.".into(),
    };
    fake.delay_once("talkReply", "2");
    fake.answer(
        "conversation",
        &feed(json!([{
            "id": "e-1", "at": now(), "kind": "reply", "member": "alice", "participant": "backend",
            "inReplyTo": [message.as_str()], "text": "On it."
        }])),
        0,
    );
    quick()
        .talk_reply(&fake.team("app"), "backend", reply())
        .await
        .unwrap();
    assert_eq!(
        fake.started("talkReply"),
        1,
        "the conversation has it: not sent twice"
    );

    fake.delay_once("talkReply", "2");
    fake.answer("conversation", &feed(json!([])), 0);
    let answered = quick()
        .talk_reply(&fake.team("app"), "backend", reply())
        .await
        .unwrap();
    assert!(!answered.held);
    assert_eq!(
        fake.started("talkReply"),
        3,
        "not in the conversation: run once more"
    );
    assert_eq!(fake.finished("talkReply"), 1);
}

#[tokio::test]
async fn what_is_not_a_stall_is_not_run_again() {
    let fake = agent_ops();
    fake.answer(
        "ask",
        r#"{"error":{"status":409,"message":"already asked"}}"#,
        1,
    );
    let error = quick()
        .ask(&fake.team("app"), "backend", question())
        .await
        .unwrap_err();
    assert_eq!(
        (error.status, error.message.as_str()),
        (409, "already asked")
    );
    assert!(!error.is_stall());
    assert_eq!(fake.started("ask"), 1);
    fake.answer("ask", "not json", 3);
    let error = quick()
        .ask(&fake.team("app"), "backend", question())
        .await
        .unwrap_err();
    assert!(error.status >= 500 && !error.is_stall(), "{error:?}");
    assert_eq!(
        fake.started("ask"),
        2,
        "one more run for the second ask, none for a failure that is no stall"
    );
}

/// The numbers of the issue: a runtime that answers after 25 s (the machine stalls) is not answered in the 20 s the node
/// waits, and the second run is taken, within the 45 s a tool of an agent waits for the node. The ask is filed once.
#[tokio::test]
async fn a_runtime_that_takes_25_seconds_the_first_time_files_the_ask_once_within_45_seconds() {
    let fake = agent_ops();
    fake.delay_once("ask", "25");
    let began = std::time::Instant::now();
    let asked = CommandRuntime::default()
        .ask(&fake.team("app"), "backend", question())
        .await
        .unwrap();
    assert_eq!(asked.id, "r-9");
    let took = began.elapsed();
    assert!(
        took >= Duration::from_secs(20),
        "the first run was waited for 20 s: {took:?}"
    );
    assert!(
        took < Duration::from_secs(30),
        "and the second run answered at once: {took:?}"
    );
    assert_eq!(fake.started("ask"), 2);
    assert_eq!(fake.finished("ask"), 1, "taken once");
}

#[tokio::test]
async fn a_second_run_that_is_not_answered_either_may_have_been_taken_late_and_is_looked_for_again()
{
    let fake = agent_ops();
    fake.delay("ask", "5");
    // The request is not there at the first look, and is there once the second run has been waited for.
    let dir = fake.path().to_path_buf();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(700)).await;
        std::fs::write(dir.join("view.json"), view_with(filed_by_the_ask)).unwrap();
    });
    let asked = quick()
        .ask(&fake.team("app"), "backend", question())
        .await
        .unwrap();
    assert_eq!(
        asked.id, "r-late",
        "found at the last look, so it is not told as not taken"
    );
    assert_eq!(fake.started("ask"), 2, "two runs, and no third");
}
