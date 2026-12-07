//! The node's own writes (agency#3449): one run each, under the `writeId` the node gives, and a failure that says how far
//! the run got, since that decides whether the node may make it again: not run (before the process existed, or the
//! runtime could not be described), not listed, the runtime's own error, or no answer after the process started.
mod common;

use agency_adapters::runtime::{CommandRuntime, DescribeAgain, StallPolicy};
use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::ports::{NodeWriteError, TeamRuntime};
use agency_proto::agent_tools::{AgentClose, Ask, Asked};
use agency_proto::runtime::WriteId;
use common::*;
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn describing(features: &str) -> String {
    format!(
        r#"{{"result":{{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide","ask","close"],"label":"App"{features}}}}}"#
    )
}

/// A runtime that lists `ask` and `close` (and `writeId` when `with_key`), and files the request as `r-9`.
fn listing(with_key: bool) -> Fake {
    let fake = Fake::new();
    let features = if with_key {
        r#","features":["writeId"]"#
    } else {
        ""
    };
    fake.answer("describe", &describing(features), 0);
    fake.answer("ask", r#"{"result":{"id":"r-9"}}"#, 0);
    fake.answer("close", r#"{"result":{}}"#, 0);
    fake
}

/// The command runtime with a first wait of 3 s, so that a run that is held stalls soon.
fn quick() -> CommandRuntime {
    CommandRuntime::default().stalling(StallPolicy {
        first: Duration::from_secs(3),
        ..StallPolicy::default()
    })
}

fn request() -> Ask {
    serde_json::from_value(
        json!({ "kind": "question", "title": "A rule is broken", "context": "Since 10:00." }),
    )
    .unwrap()
}

fn key() -> WriteId {
    WriteId::from_bytes([7; 16])
}

async fn ask(fake: &Fake, write_id: Option<WriteId>) -> Result<Asked, NodeWriteError> {
    quick()
        .node_ask(&fake.team("app"), "rules", request(), write_id)
        .await
}

#[tokio::test]
async fn an_answer_is_the_request_filed_by_one_run_under_the_key_given() {
    let fake = listing(true);
    let asked = ask(&fake, Some(key())).await.unwrap();
    assert_eq!(asked.id, "r-9");
    assert_eq!(fake.read("calls"), "describe\nask\n");
    let sent = &fake.inputs("ask")[0];
    assert_eq!(sent["writeId"], json!(key().as_str()));
    assert_eq!(
        (sent["from"].clone(), sent["title"].clone()),
        (json!("rules"), json!("A rule is broken"))
    );
}

#[tokio::test]
async fn a_call_without_a_key_sends_none() {
    let fake = listing(true);
    ask(&fake, None).await.unwrap();
    assert!(fake.inputs("ask")[0].get("writeId").is_none());
}

#[tokio::test]
async fn the_runtimes_own_error_is_answered_and_the_op_is_run_once() {
    for (status, exit) in [(503, 1), (429, 1), (409, 1)] {
        let fake = listing(true);
        let error = format!(r#"{{"error":{{"status":{status},"message":"no"}}}}"#);
        fake.answer("ask", &error, exit);
        match ask(&fake, Some(key())).await {
            Err(NodeWriteError::Answered(error)) => assert_eq!(error.status, status),
            other => panic!("{status}: {other:?}"),
        }
        assert_eq!(fake.read("calls"), "describe\nask\n");
    }
}

#[tokio::test]
async fn a_run_that_writes_no_response_or_ends_without_one_is_no_answer_and_is_not_made_again() {
    for (output, exit) in [("not json", 3), ("", 1)] {
        let fake = listing(true);
        fake.answer("ask", output, exit);
        assert_eq!(
            ask(&fake, Some(key())).await,
            Err(NodeWriteError::NoAnswer),
            "{output:?}"
        );
        assert_eq!(fake.read("calls"), "describe\nask\n");
    }
}

#[tokio::test]
async fn a_run_that_is_not_answered_in_time_is_no_answer() {
    let fake = listing(true);
    fake.hold("ask");
    assert_eq!(ask(&fake, Some(key())).await, Err(NodeWriteError::NoAnswer));
    assert_eq!(fake.started("ask"), 1);
}

#[tokio::test]
async fn a_runtime_whose_command_does_not_start_is_not_run() {
    let missing = RuntimeCommand::of(vec!["/nonexistent/agency-runtime".to_owned()]);
    let team = HostedTeam::new(id("acme"), id("app"), id("alice"), missing);
    let result = quick()
        .node_ask(&team, "rules", request(), Some(key()))
        .await;
    assert!(
        matches!(result, Err(NodeWriteError::NotRun(_))),
        "{result:?}"
    );
}

#[tokio::test]
async fn a_runtime_that_does_not_list_the_op_or_the_key_is_not_run() {
    let fake = Fake::new();
    let result = ask(&fake, None).await;
    assert!(
        matches!(&result, Err(NodeWriteError::NotListed(error)) if error.status == 404),
        "{result:?}"
    );
    let without_key = listing(false);
    let result = ask(&without_key, Some(key())).await;
    assert!(
        matches!(&result, Err(NodeWriteError::NotListed(error)) if error.status == 409),
        "{result:?}"
    );
    for one in [&fake, &without_key] {
        assert_eq!(one.started("ask"), 0, "never run");
    }
}

#[tokio::test]
async fn a_close_is_one_run_with_who_closes_and_the_note() {
    let fake = listing(true);
    let close = AgentClose {
        request: "r-9".into(),
        note: Some("The rule is kept again.".into()),
    };
    quick()
        .node_close(&fake.team("app"), "rules", close, Some(key()))
        .await
        .unwrap();
    let sent = &fake.inputs("close")[0];
    assert_eq!(
        (
            sent["request"].clone(),
            sent["from"].clone(),
            sent["writeId"].clone()
        ),
        (json!("r-9"), json!("rules"), json!(key().as_str()))
    );
    assert_eq!(fake.started("close"), 1);
}

#[tokio::test]
async fn a_fresh_describe_is_never_the_kept_one() {
    let fake = listing(true);
    let runtime = quick();
    let team = fake.team("app");
    assert!(runtime.described(&team).await.unwrap().takes_write_id());
    fake.answer("describe", &describing(""), 0);
    assert!(
        runtime.described(&team).await.unwrap().takes_write_id(),
        "the kept one"
    );
    assert!(!runtime.described_now(&team).await.unwrap().takes_write_id());
    fake.answer("describe", "not json", 3);
    assert!(
        runtime.described_now(&team).await.is_err(),
        "a failure, never the kept one"
    );
}

#[tokio::test]
async fn a_kept_description_that_lacks_ask_or_close_is_described_again() {
    for kept_lists in ["ask", "close"] {
        let fake = listing(true);
        let one_op = format!(
            r#"{{"result":{{"runtimes":["agency-runtime/1"],"ops":["describe","{kept_lists}"],"label":"App"}}}}"#
        );
        fake.answer("describe", &one_op, 0);
        let runtime = quick().describing_again(DescribeAgain {
            kept_for: Duration::from_secs(3_600),
            lacking_after: Duration::ZERO,
        });
        let team = fake.team("app");
        runtime.described(&team).await.unwrap();
        fake.answer("describe", &describing(""), 0);
        let described = runtime.described(&team).await.unwrap();
        assert!(
            described.supports("ask") && described.supports("close"),
            "{kept_lists}"
        );
    }
}

#[tokio::test]
async fn a_command_that_does_not_start_at_the_write_is_not_run_though_its_description_is_kept() {
    let fake = listing(true);
    let runtime = quick();
    runtime.described(&fake.team("app")).await.unwrap();
    let missing = RuntimeCommand::of(vec!["/nonexistent/agency-runtime".to_owned()]);
    let team = HostedTeam::new(id("acme"), id("app"), id("alice"), missing);
    let result = runtime
        .node_ask(&team, "rules", request(), Some(key()))
        .await;
    assert!(
        matches!(result, Err(NodeWriteError::NotRun(_))),
        "{result:?}"
    );
    assert_eq!(
        fake.read("calls"),
        "describe\n",
        "described once, by the command that works"
    );
}

/// The command runtime with a first wait of 3 s and a log that keeps its lines.
fn logging() -> (CommandRuntime, Arc<Mutex<Vec<String>>>) {
    let lines: Arc<Mutex<Vec<String>>> = Arc::default();
    let kept = Arc::clone(&lines);
    let runtime = CommandRuntime::with_log(Box::new(move |line| {
        kept.lock().unwrap().push(line.to_owned());
    }))
    .stalling(StallPolicy {
        first: Duration::from_secs(3),
        ..StallPolicy::default()
    });
    (runtime, lines)
}

/// The key is a secret of the node (a record that a process of the same account planted could answer for a write that never
/// ran only if it knew the key in advance): it reaches no log line and no answer of the node, even when the runtime says it
/// back in its error or in output that is not a response. The runtime's own words stay.
#[tokio::test]
async fn a_write_id_a_runtime_says_back_reaches_no_log_and_no_answer_of_the_node() {
    let said =
        r#"{"error":{"status":503,"message":"cannot file under @WRITE_ID@ (again @WRITE_ID@)"}}"#;
    let (runtime, lines) = logging();
    let fake = listing(true);
    fake.answer("ask", said, 1);
    fake.answer("close", said, 1);
    let team = fake.team("app");
    let key = key();
    let asked = runtime
        .node_ask(&team, "rules", request(), Some(key.clone()))
        .await;
    let closed = runtime
        .node_close(
            &team,
            "rules",
            AgentClose {
                request: "r-9".into(),
                note: None,
            },
            Some(key.clone()),
        )
        .await;
    let mut answers = Vec::new();
    for outcome in [asked.map(|_| ()), closed] {
        let Err(NodeWriteError::Answered(error)) = outcome else {
            panic!("the runtime's own error is the answer: {outcome:?}");
        };
        answers.push(error.message);
    }
    fake.answer("ask", "not a response @WRITE_ID@", 0);
    let other = WriteId::from_bytes([8; 16]);
    let silent = runtime
        .node_ask(&team, "rules", request(), Some(other.clone()))
        .await;
    assert_eq!(silent.unwrap_err(), NodeWriteError::NoAnswer);
    let log = lines.lock().unwrap().join("\n");
    assert!(
        log.contains("cannot file under"),
        "the failure was logged: {log:?}"
    );
    for one in [&key, &other] {
        assert!(!log.contains(one.as_str()), "a log line holds a key: {log}");
    }
    for answer in &answers {
        assert!(answer.starts_with("cannot file under"), "{answer}");
        assert!(
            !answer.contains(key.as_str()),
            "an answer holds the key: {answer}"
        );
    }
}

/// A write that is answered logs nothing of its own, and so nothing that could hold the key.
#[tokio::test]
async fn an_answered_write_logs_no_line_that_holds_the_key() {
    let (runtime, lines) = logging();
    let fake = listing(true);
    let team = fake.team("app");
    runtime
        .node_ask(&team, "rules", request(), Some(key()))
        .await
        .unwrap();
    let log = lines.lock().unwrap().join("\n");
    assert!(!log.contains(key().as_str()), "{log}");
}

/// A runtime that writes no response says what went wrong on its stderr, and the node keeps up to 300 characters of it in
/// the failure it logs. The key is taken out of it first: whole, or at the edge of the cut, where a copy that was cut would
/// leave a part of it.
#[tokio::test]
async fn a_write_id_a_runtime_writes_on_stderr_reaches_no_log_whole_or_cut() {
    let (runtime, lines) = logging();
    let fake = listing(true);
    fake.answer("ask", "", 3);
    let team = fake.team("app");
    let early = key();
    fake.say_on_stderr("ask", "cannot file under @WRITE_ID@\n");
    let outcome = runtime
        .node_ask(&team, "rules", request(), Some(early.clone()))
        .await;
    assert_eq!(outcome.unwrap_err(), NodeWriteError::NoAnswer);
    let at_the_edge = WriteId::from_bytes([9; 16]);
    fake.say_on_stderr("ask", &format!("{} @WRITE_ID@", "x".repeat(285)));
    let outcome = runtime
        .node_ask(&team, "rules", request(), Some(at_the_edge.clone()))
        .await;
    assert_eq!(outcome.unwrap_err(), NodeWriteError::NoAnswer);
    let log = lines.lock().unwrap().join("\n");
    assert!(
        log.contains("cannot file under") && log.contains(&"x".repeat(285)),
        "the failure was logged with what the runtime wrote: {log:?}"
    );
    for one in [&early, &at_the_edge] {
        assert!(!log.contains(one.as_str()), "a log line holds a key: {log}");
        let part = &one.as_str()[..8];
        assert!(
            !log.contains(part),
            "a log line holds a part of a key: {log}"
        );
    }
}
