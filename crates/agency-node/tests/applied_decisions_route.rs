//! `GET /api/orgs/<org>/teams/<team>/applied-decisions` and `agency decisions --json`: the owner reads the lines of a
//! team's decision record, worked out by the same function, and no one else does.
mod common;

use agency_core::decisions::{accept_envelope, Accepted};
use agency_proto::applied_decisions::AppliedDecisions;
use agency_proto::{AccountKey, Envelope, EnvelopeId, EnvelopeKind, Kind, Payload, Signed};
use common::guests::{call, with_guest, CAROL};
use common::{device, id, signed_answer, Running};
use reqwest::Method;
use serde_json::Value;

const OWNER: &str = "alice@example.com";
const ROUTE: &str = "/api/orgs/acme/teams/app/applied-decisions";

async fn accept(running: &Running, signed: Signed<Envelope>) {
    let accepted = accept_envelope(&running.node, &id("acme"), &id("app"), signed).await;
    assert_eq!(accepted.unwrap(), Accepted::Applied);
}

/// A priority decision on `app#12` at the node's time.
fn prioritize(running: &Running, key: &AccountKey, byte: u8) -> Signed<Envelope> {
    let body = Envelope {
        id: EnvelopeId::from_bytes([byte; 16]),
        kind: EnvelopeKind::Prioritize,
        org: id("acme"),
        team: id("app"),
        target: "app#12".into(),
        payload: Payload {
            text: String::new(),
            choice: Some("high".into()),
            seen: None,
        },
        account: running.node.account(),
        at: running.node.now_text(),
    };
    Signed::sign(Kind::Envelope, body, key.public().device_id(), key).unwrap()
}

/// alice's node after one answer and three priorities, each a minute after the one before.
async fn alice_with_four_decisions() -> Running {
    let (alice, _) = with_guest().await;
    // The command reads the record by the system's clock and the node by the test's, which stands at T0: the
    // longest keep the setting allows, so that the days of these decisions stay kept for the command as well.
    alice
        .node
        .update_config(|config| config.audit.keep_days = 3650)
        .unwrap();
    let key = device(&alice).await;
    accept(&alice, signed_answer(&alice, &key, "r-1", "a")).await;
    for byte in 201..=203 {
        alice
            .clock
            .advance(agency_proto::clock::Duration::minutes(1));
        accept(&alice, prioritize(&alice, &key, byte)).await;
    }
    alice
}

/// What `agency decisions --org acme --team app --json` prints at the node's data directory, one line each.
fn printed_by_the_command(alice: &Running, extra: &[&str]) -> Vec<Value> {
    let output = common::agency_in(&alice.data_dir())
        .args(["decisions", "--org", "acme", "--team", "app", "--json"])
        .args(extra)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

async fn read(alice: &Running, email: &str, query: &str) -> (u16, Value) {
    call(alice, Method::GET, &format!("{ROUTE}{query}"), email, None).await
}

#[tokio::test]
async fn the_owner_reads_what_the_command_prints_for_the_same_team() {
    let alice = alice_with_four_decisions().await;

    let (status, answer) = read(&alice, OWNER, "").await;

    assert_eq!(status, 200, "{answer}");
    let record: AppliedDecisions = serde_json::from_value(answer.clone()).unwrap();
    assert_eq!(record.entries.len(), 4, "{answer}");
    assert_eq!(record.entries[0].target, "r-1");
    assert_eq!(
        answer["entries"].as_array().unwrap(),
        &printed_by_the_command(&alice, &[]),
        "the route and the command answer the same lines"
    );
    assert!(
        answer.get("more").is_none(),
        "more is left out when there is none"
    );
}

#[tokio::test]
async fn a_line_says_when_the_request_it_answered_was_asked_and_a_priority_says_nothing() {
    let (alice, _) = with_guest().await;
    let key = device(&alice).await;
    // When the memory runtime says each of its requests was raised.
    let raised = "2026-01-01T00:00:00Z".to_owned();
    accept(&alice, signed_answer(&alice, &key, "r-1", "a")).await;
    accept(&alice, prioritize(&alice, &key, 201)).await;

    let (status, answer) = read(&alice, OWNER, "").await;

    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["entries"][0]["askedAt"], Value::String(raised));
    assert!(answer["entries"][1].get("askedAt").is_none(), "{answer}");
}

#[tokio::test]
async fn since_keeps_the_later_lines_as_the_command_does() {
    let alice = alice_with_four_decisions().await;
    let (_, all) = read(&alice, OWNER, "").await;
    let at = all["entries"][2]["appliedAt"].as_str().unwrap().to_owned();

    let (status, answer) = read(&alice, OWNER, &format!("?since={at}")).await;

    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["entries"].as_array().unwrap().len(), 2);
    assert_eq!(
        answer["entries"].as_array().unwrap(),
        &printed_by_the_command(&alice, &["--since", &at]),
    );
    assert_eq!(read(&alice, OWNER, "?since=yesterday").await.0, 400);
}

#[tokio::test]
async fn a_limit_cuts_the_answer_says_there_is_more_and_after_gives_the_rest() {
    let alice = alice_with_four_decisions().await;
    let (_, all) = read(&alice, OWNER, "").await;
    let all = all["entries"].as_array().unwrap().clone();

    let mut joined: Vec<Value> = vec![];
    let mut query = "?limit=3".to_owned();
    for _ in 0..all.len() {
        let (status, page) = read(&alice, OWNER, &query).await;
        assert_eq!(status, 200, "{page}");
        let entries = page["entries"].as_array().unwrap();
        assert!(entries.len() <= 3);
        joined.extend(entries.clone());
        if page.get("more") != Some(&Value::Bool(true)) {
            break;
        }
        assert_eq!(entries.len(), 3, "a cut page is a full one");
        let last = entries.last().unwrap()["id"].as_str().unwrap();
        query = format!("?limit=3&after={last}");
    }

    assert_eq!(joined, all, "the pages, joined, are the whole record");
    for bad in ["?limit=0", "?limit=1001", "?limit=x", "?after=r-1"] {
        assert_eq!(read(&alice, OWNER, bad).await.0, 400, "{bad}");
    }
    let unknown = format!("?after={}", "ab".repeat(16));
    assert_eq!(
        read(&alice, OWNER, &unknown).await.0,
        400,
        "a decision this node does not keep"
    );
}

#[tokio::test]
async fn only_the_owner_reads_it_and_only_for_a_team_this_node_runs() {
    let alice = alice_with_four_decisions().await;

    for email in [CAROL, "dave@example.com"] {
        let (status, answer) = read(&alice, email, "").await;
        assert_eq!(status, 403, "{email}: {answer}");
        assert!(answer.get("entries").is_none(), "{email}: {answer}");
    }

    for path in [
        "/api/orgs/acme/teams/other/applied-decisions",
        "/api/orgs/nope/teams/app/applied-decisions",
        "/api/orgs/acme/teams/a.b/applied-decisions",
    ] {
        let (status, _) = call(&alice, Method::GET, path, OWNER, None).await;
        assert_eq!(status, 404, "{path}");
    }
}

#[tokio::test]
async fn the_command_names_a_team_this_node_does_not_run() {
    let alice = alice_with_four_decisions().await;
    let output = common::agency_in(&alice.data_dir())
        .args(["decisions", "--org", "acme", "--team", "other"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("does not run acme/other"),
        "{output:?}"
    );
}

#[tokio::test]
async fn the_text_form_says_who_decided_what() {
    let alice = alice_with_four_decisions().await;
    let output = common::agency_in(&alice.data_dir())
        .args(["decisions", "--org", "acme", "--team", "app"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    let first = text.lines().next().unwrap();
    assert!(
        first.starts_with("2026-11-24T12:00:00Z answer r-1 by alice from device d-"),
        "{first}"
    );
    assert_eq!(text.lines().count(), 4);
}
