//! What the evaluation tests share: the facts a node's delivery source reads, the team's setting up for them, and
//! the reads of its evaluation over the federation route and the Client API.
#![allow(dead_code)]
use super::{id, Running};
use agency_adapters::peers::read_headers;
use agency_core::delivery::{DeliveryFacts, MainRun, MergedPullRequest, Verdict};
use agency_core::read_auth::sign_read;
use agency_proto::clock;
use agency_proto::Id;
use reqwest::{Client, StatusCode};
use serde_json::Value;

pub fn at(raw: &str) -> agency_proto::clock::OffsetDateTime {
    clock::parse(raw).unwrap()
}

/// Facts at the node's time (2026-11-24T12:00Z): a feature merged that morning, and CI red since 11:00.
pub fn facts() -> DeliveryFacts {
    DeliveryFacts {
        pull_requests: vec![MergedPullRequest {
            repo: "acme/app".into(),
            number: 101,
            title: "feat(web): add a screen".into(),
            body: String::new(),
            opened_at: at("2026-11-24T08:00:00Z"),
            merged_at: at("2026-11-24T09:00:00Z"),
            first_commit_at: Some(at("2026-11-24T07:00:00Z")),
            has_issue: true,
            issue_started_at: Some(at("2026-11-24T06:00:00Z")),
            closes_incident: false,
            work_type: None,
            board: vec![],
        }],
        runs: vec![MainRun {
            repo: "acme/app".into(),
            commit: "abc".into(),
            finished_at: at("2026-11-24T11:00:00Z"),
            verdict: Verdict::Failed,
        }],
        age: None,
    }
}

pub fn configure(alice: &Running) {
    alice
        .node
        .update_config(|config| {
            let at = config
                .teams
                .iter()
                .position(|team| team.team == id("app"))
                .expect("alice hosts acme/app");
            let team = config.teams.remove(at);
            config
                .teams
                .insert(at, team.with_delivery(vec!["acme/app".into()]));
        })
        .unwrap();
}

/// A federation read of alice's team's evaluation by `reader`, signed for `signed_path`, sent to `path`.
pub async fn federated(
    alice: &Running,
    reader: &Running,
    account: &Id,
    signed_path: &str,
    path: &str,
) -> (StatusCode, Value) {
    let auth = sign_read(
        reader.node.key(),
        account,
        "GET",
        signed_path,
        reader.node.now(),
    );
    let mut request = Client::new().get(format!("{}{path}", alice.url()));
    for (name, value) in read_headers(&auth) {
        request = request.header(name, value);
    }
    let response = request.send().await.unwrap();
    let status = response.status();
    (status, response.json().await.unwrap_or(Value::Null))
}

pub fn path(days: u32) -> String {
    format!("/fed/v1/teams/acme/app/evaluation?days={days}")
}

pub async fn client_evaluation(running: &Running, query: &str) -> (StatusCode, Value) {
    let response = Client::new()
        .get(format!("{}/api/orgs/acme/evaluation{query}", running.url()))
        .send()
        .await
        .unwrap();
    let status = response.status();
    (status, response.json().await.unwrap_or(Value::Null))
}
