//! The memory runtime's record of the node's own writes (agency#3449): a flow test scripts what each write comes to, and
//! reads what the node sent, under which key, and how it was described.
mod common;

use agency_adapters::memory::{MemoryRuntime, NodeWriteSent};
use agency_core::ports::{NodeWriteError, TeamRuntime};
use agency_proto::agent_tools::{AgentClose, Ask};
use agency_proto::runtime::{Describe, RuntimeError, WriteId};
use common::*;
use serde_json::json;

fn request() -> Ask {
    serde_json::from_value(
        json!({ "kind": "question", "title": "A rule is broken", "context": "Since 10:00." }),
    )
    .unwrap()
}

fn close() -> AgentClose {
    AgentClose {
        request: "n-1".into(),
        note: None,
    }
}

fn description(with_key: bool) -> Describe {
    serde_json::from_value(json!({
        "runtimes": ["agency-runtime/1"],
        "ops": ["describe", "ask", "close"],
        "label": "App",
        "features": if with_key { vec!["writeId"] } else { vec![] },
    }))
    .unwrap()
}

fn key(byte: u8) -> WriteId {
    WriteId::from_bytes([byte; 16])
}

#[tokio::test]
async fn a_write_with_no_outcome_scripted_is_answered_and_recorded() {
    let runtime = MemoryRuntime::default();
    let team = Fake::new().team("app");
    let first = runtime
        .node_ask(&team, "rules", request(), Some(key(1)))
        .await
        .unwrap();
    let second = runtime
        .node_ask(&team, "rules", request(), None)
        .await
        .unwrap();
    runtime
        .node_close(&team, "rules", close(), Some(key(2)))
        .await
        .unwrap();
    assert_eq!((first.id.as_str(), second.id.as_str()), ("n-1", "n-2"));
    let state = runtime.0.lock().unwrap();
    let calls = &state.node_writes.calls;
    let sent: Vec<(Option<WriteId>, bool)> = calls
        .iter()
        .map(|call| {
            (
                call.write_id.clone(),
                matches!(call.sent, NodeWriteSent::Close(_)),
            )
        })
        .collect();
    assert_eq!(
        sent,
        [(Some(key(1)), false), (None, false), (Some(key(2)), true)]
    );
    assert!(calls.iter().all(|call| call.from == "rules"));
    assert_eq!(calls[0].sent, NodeWriteSent::Ask(request()));
}

#[tokio::test]
async fn each_write_comes_to_what_was_scripted_in_order() {
    let runtime = MemoryRuntime::default();
    let team = Fake::new().team("app");
    let refused = RuntimeError {
        status: 429,
        message: "slow down".into(),
    };
    runtime.0.lock().unwrap().node_writes.outcomes = [
        Err(NodeWriteError::NoAnswer),
        Err(NodeWriteError::Answered(refused.clone())),
        Ok("r-7".to_owned()),
    ]
    .into();
    let lost = runtime
        .node_ask(&team, "rules", request(), Some(key(1)))
        .await;
    let answered = runtime
        .node_close(&team, "rules", close(), Some(key(1)))
        .await;
    let filed = runtime
        .node_ask(&team, "rules", request(), Some(key(1)))
        .await;
    assert_eq!(lost.unwrap_err(), NodeWriteError::NoAnswer);
    assert_eq!(answered.unwrap_err(), NodeWriteError::Answered(refused));
    assert_eq!(filed.unwrap().id, "r-7");
    assert_eq!(runtime.0.lock().unwrap().node_writes.calls.len(), 3);
}

#[tokio::test]
async fn a_description_is_answered_kept_or_now_and_each_ask_is_counted() {
    let runtime = MemoryRuntime::default();
    let team = Fake::new().team("app");
    let none = runtime.described(&team).await.unwrap_err();
    assert_eq!(
        none.status, 404,
        "a runtime that was not given a description cannot be described"
    );
    runtime.0.lock().unwrap().node_writes.description = Some(Ok(description(true)));
    assert!(runtime.described(&team).await.unwrap().takes_write_id());
    runtime.described_now(&team).await.unwrap();
    runtime.0.lock().unwrap().node_writes.description = Some(Ok(description(false)));
    assert!(!runtime.described_now(&team).await.unwrap().takes_write_id());
    let failed = RuntimeError {
        status: 503,
        message: "no".into(),
    };
    runtime.0.lock().unwrap().node_writes.description = Some(Err(failed.clone()));
    assert_eq!(runtime.described(&team).await.unwrap_err(), failed);
    let state = runtime.0.lock().unwrap();
    assert_eq!(
        (
            state.node_writes.described_kept,
            state.node_writes.described_now
        ),
        (3, 2)
    );
}
