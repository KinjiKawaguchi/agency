//! An account that only hosts teams (`kind: node`) reads what a node needs as a node, and nothing a team holds
//! (agency#858): its key is often kept on a shared machine, so a read of a team's view, usage, activity, evaluation,
//! effort or tickets by it is refused as a stranger's is, with the `not found` of every unauthenticated refusal.
mod common;

use agency_adapters::peers::read_headers;
use agency_core::invites::{invite, join, Joined};
use agency_core::node_accounts;
use agency_core::read_auth::sign_read;
use agency_core::routes;
use agency_core::{orgs, Error};
use agency_proto::org::Role;
use agency_proto::org_units::lift;
use agency_proto::Id;
use common::{alice, id, memory_runtime, node, Running};
use reqwest::{Client, StatusCode};
use serde_json::Value;

fn acme() -> Id {
    id("acme")
}

/// `name`, joined to alice's org as a member.
async fn joined_as(alice: &Running, name: &str) -> Running {
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let account = node(name, memory_runtime().0).await;
    let joined = join(&account.node, &link, |definition| {
        definition.label == "Acme"
    })
    .await
    .unwrap();
    assert!(matches!(joined, Joined::Member(_)), "{joined:?}");
    account
}

/// A signed read of `path` by `reader`'s account, sent to alice's node.
async fn read(alice: &Running, reader: &Running, account: &str, path: &str) -> (StatusCode, Value) {
    let auth = sign_read(
        reader.node.key(),
        &id(account),
        "GET",
        path,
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

/// What a team holds, by the route that reads it.
fn team_reads() -> Vec<(&'static str, String)> {
    let (org, team) = (acme(), id("app"));
    let since = agency_proto::Timestamp::parse("2026-11-01T00:00:00Z").unwrap();
    vec![
        ("view", routes::view(&org, &team)),
        ("usage", routes::usage(&org, &team, 7)),
        ("activity", routes::activity(&org, &team, &since, 10)),
        ("evaluation", routes::evaluation(&org, &team, 7)),
        ("effort", routes::effort(&org, &team, 7)),
        ("tickets", routes::tickets(&org, &team)),
    ]
}

/// alice's org, moved to units, with `bob` marked as an account that only hosts teams and `carol` a member.
async fn org_with_a_node_account() -> (Running, Running, Running) {
    let (alice, _) = alice().await;
    let bob = joined_as(&alice, "bob").await;
    let carol = joined_as(&alice, "carol").await;
    orgs::amend(&alice.node, &acme(), |body| {
        *body = lift(body).map_err(Error::bad_request)?;
        Ok(())
    })
    .unwrap();
    node_accounts::set_node(&alice.node, &acme(), &id("bob"), true).unwrap();
    (alice, bob, carol)
}

#[tokio::test]
async fn a_node_account_is_refused_what_a_team_holds_as_a_stranger_is() {
    let (alice, bob, _) = org_with_a_node_account().await;
    for (what, path) in team_reads() {
        let (status, answer) = read(&alice, &bob, "bob", &path).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{what}: {answer}");
        assert_eq!(answer["error"], "not found", "{what}: {answer}");
    }
}

#[tokio::test]
async fn a_member_still_reads_the_view_of_a_team() {
    let (alice, _, carol) = org_with_a_node_account().await;
    let (status, answer) = read(&alice, &carol, "carol", &routes::view(&acme(), &id("app"))).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    for (what, path) in team_reads().into_iter().skip(1) {
        let (status, answer) = read(&alice, &carol, "carol", &path).await;
        assert!(
            status != StatusCode::NOT_FOUND || answer["error"] != "not found",
            "a member is answered for {what}, not refused as a stranger: {status} {answer}"
        );
    }
}

#[tokio::test]
async fn a_node_account_still_reads_what_a_node_needs() {
    let (alice, bob, _) = org_with_a_node_account().await;
    for (what, path) in [
        ("the definition", routes::definition(&acme())),
        ("its versions", routes::versions(&acme(), 0)),
        ("about", routes::about(&acme())),
    ] {
        let (status, answer) = read(&alice, &bob, "bob", &path).await;
        assert_eq!(status, StatusCode::OK, "{what}: {answer}");
    }
}

#[tokio::test]
async fn a_node_that_is_an_account_only_hosting_teams_does_not_read_the_teams_on_other_nodes() {
    let (alice, bob, carol) = org_with_a_node_account().await;
    let current = alice.node.store().load_org(&acme()).unwrap();
    for one in [&bob, &carol] {
        // Each took the versions up to its own join, and now takes the rest, in order.
        agency_core::orgs::catch_up(&one.node, &alice.url(), &acme(), current.body.version)
            .await
            .unwrap();
        agency_core::orgs::receive(&one.node, current.clone())
            .await
            .unwrap();
    }
    let (org, team) = (acme(), id("app"));

    agency_core::views::refresh_now(&carol.node).await.unwrap();
    assert!(
        carol.node.store().load_replica(&org, &team).is_some(),
        "a person's node reads the team on another node"
    );

    // The node account's reads would be refused, so its node does not make them, and keeps no failing replica.
    let _ = agency_core::views::refresh_now(&bob.node).await;
    assert!(
        bob.node.store().load_replica(&org, &team).is_none(),
        "an account that only hosts teams reads no team's view"
    );
    assert_eq!(
        agency_core::views::waiting_lines(&bob.node),
        Vec::<String>::new()
    );
}
