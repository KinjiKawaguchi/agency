//! An agent's write when the machine the team runtime runs on stalls (agency#1502): the run that is not answered in time
//! may have been taken all the same (the runtime's server keeps handling what it was sent, and a command that the node
//! stopped may have survived), so it is never run again unless the runtime answers the same `writeId` once. After a wait the
//! node looks at what the runtime has; a runtime with `writeId` is sent the write again with the same one, any other is
//! looked at once more later; and what is not found is never told as not taken.
mod common;

use agency_adapters::runtime::{CommandRuntime, StallPolicy};
use agency_core::ports::TeamRuntime;
use agency_proto::agent_tools::{AgentClose, AgentReply, AgentTalkReply, Ask};
use agency_proto::runtime::is_write_id;
use agency_proto::EnvelopeId;
use common::*;
use serde_json::{json, Value};
use std::time::Duration;

/// The runtime stalls past 0.3 s; the node looks after 0.1 s, for at most 0.3 s, sends again for 0.6 s (a runtime with
/// `writeId`) or looks again after 0.5 s (any other).
fn quick() -> CommandRuntime {
    CommandRuntime::default().stalling(StallPolicy {
        first: Duration::from_millis(300),
        wait: Duration::from_millis(100),
        look: Duration::from_millis(300),
        again: Duration::from_millis(600),
        later: Duration::from_millis(500),
    })
}

fn describing(features: &str) -> String {
    format!(
        r#"{{"result":{{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide","ask","reply","close","talkReply","conversation","message"],"label":"App"{features}}}}}"#
    )
}

/// A runtime that takes the writes, and one that also answers the same `writeId` once.
fn plain_runtime() -> Fake {
    ready(&describing(""))
}

fn idempotent_runtime() -> Fake {
    ready(&describing(r#","features":["writeId"]"#))
}

fn ready(describe: &str) -> Fake {
    let fake = Fake::new();
    fake.answer("describe", describe, 0);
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
async fn a_runtime_with_write_id_gets_one_for_each_write_and_the_same_one_again() {
    let fake = idempotent_runtime();
    fake.delay_once("ask", "2");
    let asked = quick()
        .ask(&fake.team("app"), "backend", question())
        .await
        .unwrap();
    assert_eq!(asked.id, "r-9");
    let sent = fake.inputs("ask");
    assert_eq!(sent.len(), 2, "the stalled run and the second");
    let (first, second) = (
        sent[0]["writeId"].as_str().unwrap(),
        sent[1]["writeId"].as_str().unwrap(),
    );
    assert!(is_write_id(first), "{first}");
    assert_eq!(first, second, "the same write, the same key");
    assert_eq!(
        fake.finished("ask"),
        1,
        "the stalled run was killed before it took the ask: it is filed once"
    );

    // Another write is another key.
    quick()
        .ask(&fake.team("app"), "backend", question())
        .await
        .unwrap();
    let again = fake.inputs("ask");
    assert_ne!(again[2]["writeId"], first);
}

#[tokio::test]
async fn a_write_that_landed_late_is_answered_from_its_record_and_never_done_twice() {
    let fake = idempotent_runtime();
    // The first run takes the ask at once and answers late; what the node looks at (the view) does not show it yet.
    fake.land_first("ask");
    fake.delay_once("ask", "2");
    let asked = quick()
        .ask(&fake.team("app"), "backend", question())
        .await
        .unwrap();
    assert_eq!(asked.id, "r-9", "the answer of the first run, given again");
    assert_eq!(fake.started("ask"), 2);
    assert_eq!(fake.finished("ask"), 1, "taken once");
    assert_eq!(
        fake.replayed("ask"),
        1,
        "the second run was answered from the record of the same writeId"
    );
}

#[tokio::test]
async fn a_runtime_without_write_id_is_never_run_again_and_the_write_that_lands_is_found() {
    let fake = plain_runtime();
    fake.land_first("ask");
    fake.delay_once("ask", "2");
    // The request is not in the view at the first look (0.4 s), and is there at the last one (0.9 s).
    let dir = fake.path().to_path_buf();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(600)).await;
        std::fs::write(dir.join("view.json"), view_with(filed_by_the_ask)).unwrap();
    });
    let asked = quick()
        .ask(&fake.team("app"), "backend", question())
        .await
        .unwrap();
    assert_eq!(asked.id, "r-late", "found at the last look");
    assert_eq!(
        fake.started("ask"),
        1,
        "never run again: it could have been done twice"
    );
    assert_eq!(fake.finished("ask"), 1);
    assert!(
        fake.inputs("ask")[0].get("writeId").is_none(),
        "no key for a runtime that does not list the feature"
    );
}

#[tokio::test]
async fn what_is_not_found_is_told_as_one_that_may_still_be_taken_never_as_not_taken() {
    // A runtime without `writeId`.
    let fake = plain_runtime();
    fake.delay("ask", "5");
    let error = quick()
        .ask(&fake.team("app"), "backend", question())
        .await
        .unwrap_err();
    assert!(error.is_stall(), "{error:?}");
    for said in [
        "did not answer within 0.3 seconds",
        "the request was not in what the team has 0.5 seconds later",
        "the machine the team runs on is busy",
        "the request may still be taken",
        "look at what the team has before you do it again",
    ] {
        assert!(error.message.contains(said), "{said}: {}", error.message);
    }
    assert!(
        !error.message.contains("was not taken"),
        "{}",
        error.message
    );
    assert_eq!(fake.started("ask"), 1);

    // A runtime with `writeId`, that does not answer the second run either.
    let fake = idempotent_runtime();
    fake.delay("ask", "5");
    let error = quick()
        .ask(&fake.team("app"), "backend", question())
        .await
        .unwrap_err();
    assert!(
        error
            .message
            .contains("nor again within 0.6 seconds after a wait of 0.1 seconds"),
        "{}",
        error.message
    );
    assert!(
        error.message.contains("may still be taken") && !error.message.contains("was not taken"),
        "{}",
        error.message
    );
    assert_eq!(fake.started("ask"), 2);
}

#[tokio::test]
async fn an_old_request_of_the_same_words_is_not_the_ask() {
    let fake = plain_runtime();
    fake.delay_once("ask", "2");
    // The same request, filed years ago: it does not stand for this ask.
    fake.answer(
        "view",
        &view_with(|view| {
            filed_by_the_ask(view);
            let last = view["requests"].as_array().unwrap().len() - 1;
            view["requests"][last]["createdAt"] = json!("2020-01-01T00:00:00Z");
        }),
        0,
    );
    let error = quick()
        .ask(&fake.team("app"), "backend", question())
        .await
        .unwrap_err();
    assert!(
        error.message.contains("may still be taken"),
        "{}",
        error.message
    );
}

#[tokio::test]
async fn a_view_that_cannot_be_read_says_it_is_not_known_whether_the_write_was_taken() {
    let fake = idempotent_runtime();
    fake.delay("ask", "5");
    fake.delay("view", "5");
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
    assert_eq!(
        fake.started("ask"),
        1,
        "not sent again when it could not be looked for"
    );
}

#[tokio::test]
async fn a_reply_a_close_and_a_talk_reply_taken_late_are_found_and_carry_the_key() {
    let fake = idempotent_runtime();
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
        "found in the thread: not sent again"
    );
    assert!(is_write_id(
        fake.inputs("reply")[0]["writeId"].as_str().unwrap()
    ));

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
    assert_eq!(
        fake.started("close"),
        1,
        "the request is gone from the view: closed"
    );

    // The request is still there: the close is sent again with its key, and taken once.
    fake.delay_once("close", "2");
    fake.answer("view", &format!(r#"{{"result":{SAMPLE}}}"#), 0);
    quick()
        .close(&fake.team("app"), "backend", close)
        .await
        .unwrap();
    assert_eq!(fake.started("close"), 3);
    assert_eq!(fake.finished("close"), 1);
    let sent = fake.inputs("close");
    assert_eq!(
        sent[1]["writeId"], sent[2]["writeId"],
        "the same key for the stalled run and the second"
    );
}

fn feed(entries: Value) -> String {
    format!(
        r#"{{"result":{{"org":"acme","team":"app","entries":{entries},"cursor":"c-1","truncated":false}}}}"#
    )
}

#[tokio::test]
async fn a_reply_to_a_message_is_found_in_the_conversation_and_otherwise_sent_again_with_its_key() {
    let fake = idempotent_runtime();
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
    assert_eq!(fake.started("talkReply"), 1);

    fake.delay_once("talkReply", "2");
    fake.answer("conversation", &feed(json!([])), 0);
    let answered = quick()
        .talk_reply(&fake.team("app"), "backend", reply())
        .await
        .unwrap();
    assert!(!answered.held);
    assert_eq!(fake.started("talkReply"), 3);
    assert_eq!(fake.finished("talkReply"), 1);
}

#[tokio::test]
async fn what_is_not_a_stall_is_not_run_again() {
    let fake = idempotent_runtime();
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
        "one run for the second ask, none more for a failure that is no stall"
    );
}

/// The key is a secret of the node: a record that a process of the same account planted could answer for a write that never ran
/// only if it knew the key in advance (the harness's review). So the node draws each key at random, with at least 128
/// bits, and writes it to no log and to no answer it gives.
#[tokio::test]
async fn a_write_id_is_drawn_at_random_with_128_bits_and_reaches_no_log_and_no_answer() {
    use std::sync::{Arc, Mutex};
    let lines: Arc<Mutex<Vec<String>>> = Arc::default();
    let kept = lines.clone();
    let runtime = CommandRuntime::with_log(Box::new(move |line| {
        kept.lock().unwrap().push(line.to_owned())
    }))
    .stalling(StallPolicy {
        first: Duration::from_millis(300),
        wait: Duration::from_millis(100),
        look: Duration::from_millis(300),
        again: Duration::from_millis(300),
        later: Duration::from_millis(100),
    });
    let fake = idempotent_runtime();
    // Every run stalls and then fails, so that everything the node could log or answer is produced.
    fake.delay("ask", "5");
    let mut answers = vec![];
    for _ in 0..4 {
        let error = runtime
            .ask(&fake.team("app"), "backend", question())
            .await
            .unwrap_err();
        answers.push(error.message);
    }
    fake.answer("ask", r#"{"error":{"status":500,"message":"broke"}}"#, 1);
    fake.delay("ask", "0");
    for _ in 0..2 {
        let error = runtime
            .ask(&fake.team("app"), "backend", question())
            .await
            .unwrap_err();
        answers.push(error.message);
    }
    let sent = fake.inputs("ask");
    let keys: Vec<&str> = sent
        .iter()
        .map(|one| one["writeId"].as_str().unwrap())
        .collect();
    let mut once: Vec<&str> = keys.clone();
    once.sort_unstable();
    once.dedup();
    // Four writes whose two runs share a key, and two more that were sent once: six keys, none the same as another's.
    assert_eq!(once.len(), 6, "{keys:?}");
    for key in &keys {
        assert!(is_write_id(key));
        assert!(
            key.len() >= 32 && key.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "128 bits of hexadecimal at least: {key}"
        );
    }
    assert!(
        keys.iter().any(|key| *key != "0".repeat(32)),
        "not a constant"
    );
    let said = lines.lock().unwrap().join("\n");
    assert!(
        !said.is_empty(),
        "the node logged the failures, so the log was looked at"
    );
    for key in &keys {
        assert!(!said.contains(key), "a log line holds a key: {said}");
        for answer in &answers {
            assert!(!answer.contains(key), "an answer holds a key: {answer}");
        }
    }
}
