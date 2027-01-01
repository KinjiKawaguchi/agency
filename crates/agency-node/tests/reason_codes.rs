//! The reason code a node sets for the error of a replica it could not renew (docs/protocol.md, "Reason codes"). The
//! code is set from what this node saw (a status, a failed read, a check of the answer), whatever the other node
//! wrote, and the text stays beside it. The codes of a node's funding are in `funding_overview.rs`.
mod common;

use agency_core::orgs;
use agency_core::views::refresh;
use agency_proto::org::TeamPlace;
use agency_proto::reason::ReasonCode;
use common::{alice, body, get, id, Running, TOKEN};
use reqwest::StatusCode;
use serde_json::{json, Value};

/// An origin where nothing listens.
fn closed_origin() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    origin
}

/// A node that answers every read with `status` and `answer`.
async fn node_answering(status: u16, answer: Value) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let status = axum::http::StatusCode::from_u16(status).unwrap();
    let app = axum::Router::new().fallback(move || {
        let answer = answer.clone();
        async move { (status, axum::Json(answer)) }
    });
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    origin
}

/// A proxy, or a tunnel, in front of a node that is down: it answers every read with `status` and a page of its own.
async fn proxy_answering(status: u16) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let status = axum::http::StatusCode::from_u16(status).unwrap();
    let app = axum::Router::new()
        .fallback(move || async move { (status, axum::response::Html("<h1>Host is down</h1>")) });
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    origin
}

fn place_team(alice: &Running, team: &str, origin: &str) {
    orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id(team), team, origin),
    )
    .unwrap();
}

/// The error and its code of the replica of `team` after one read.
async fn replica_error(alice: &Running, team: &str) -> (Option<String>, Option<ReasonCode>) {
    refresh(&alice.node).await.unwrap();
    let replica = alice
        .node
        .store()
        .load_replica(&id("acme"), &id(team))
        .unwrap()
        .unwrap();
    (replica.error, replica.error_code)
}

#[tokio::test]
async fn a_replica_that_could_not_be_read_says_why_as_a_code_next_to_its_words() {
    let (alice, _) = alice().await;
    let sample: Value =
        serde_json::from_str(include_str!("../../../testdata/teamview.sample.json")).unwrap();
    let cases = [
        ("gone", closed_origin(), ReasonCode::CouldNotReach),
        (
            "broken",
            node_answering(500, json!({ "error": "disk is full" })).await,
            ReasonCode::Refused,
        ),
        (
            "proxied",
            proxy_answering(530).await,
            ReasonCode::CouldNotReach,
        ),
        (
            "missing",
            node_answering(404, json!({ "error": "not found" })).await,
            ReasonCode::NotServed,
        ),
        (
            "garbled",
            node_answering(200, json!("not a view")).await,
            ReasonCode::CouldNotReach,
        ),
        (
            "wrong",
            // A view of another team than the one asked for.
            node_answering(200, json!({ "view": sample })).await,
            ReasonCode::BadAnswer,
        ),
    ];
    for (team, origin, _) in &cases {
        place_team(&alice, team, origin);
    }
    for (team, _, code) in cases {
        let (error, kept) = replica_error(&alice, team).await;
        assert_eq!(kept, Some(code), "{team}: {error:?}");
        assert!(
            error.is_some_and(|text| !text.is_empty()),
            "{team}: the text stays"
        );
    }
}

#[tokio::test]
async fn the_client_api_gives_the_code_beside_the_error_of_a_replica() {
    let (alice, _) = alice().await;
    place_team(&alice, "gone", &closed_origin());
    refresh(&alice.node).await.unwrap();
    // A view this node read before, so that the snapshot is served with the failed read beside it.
    let sample: agency_proto::TeamView =
        serde_json::from_str(include_str!("../../../testdata/teamview.sample.json")).unwrap();
    let mut kept = alice
        .node
        .store()
        .load_replica(&id("acme"), &id("gone"))
        .unwrap()
        .unwrap();
    kept.view = Some(agency_proto::TeamView {
        team: id("gone"),
        ..sample
    });
    alice
        .node
        .store()
        .save_replica(&id("acme"), &id("gone"), &kept)
        .unwrap();
    let (status, snapshot) = body(
        get(&alice, "/api/orgs/acme/teams/gone/view")
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{snapshot}");
    assert_eq!(snapshot["source"]["kind"], "replica");
    assert_eq!(
        snapshot["source"]["errorCode"], "couldNotReach",
        "{snapshot}"
    );
    assert!(snapshot["source"]["error"].is_string(), "{snapshot}");
}
