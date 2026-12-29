//! An account that only hosts teams (`kind: node`) reads what a node needs as a node, and nothing a team holds
//! (agency#858): its key is often kept on a shared machine, so a read of a team's view, activity, evaluation, effort or
//! tickets by it is refused as a stranger's is, with the `not found` of every unauthenticated refusal. Its usage is
//! read as cost only, since the org's weekly budget counts what the teams on other nodes spent.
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
use std::sync::{Arc, Mutex};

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

/// The `/fed/v1/teams/<org>/<team>/<name>` reads a node account is refused, and the ones it is not: every GET route
/// of that shape in the router is in one of the two, so a route added later (a conversation, say) is decided here
/// when it is added, and cannot use `verify_read_once` unseen.
const REFUSED_TO_A_NODE_ACCOUNT: [&str; 9] = [
    "requests-in-talk",
    "timelines",
    "view",
    "activity",
    "evaluation",
    "effort",
    "tickets",
    "conversations",
    "agent-message-copies",
];
/// The team reads only the org's root account makes, refused to every other member too.
const READ_BY_THE_ROOT_ONLY: [&str; 1] = ["agent-message-copies"];
const READ_BY_A_NODE_ACCOUNT: [(&str, &str); 2] = [
    (
        "usage",
        "the cost the org's weekly budget counts, and no more",
    ),
    (
        "agent-messages/{id}",
        "an agent message the team's agent wrote, which the addressee's team's node reads back by its id to take it",
    ),
];

/// What a team holds, by the route that reads it.
fn team_reads() -> Vec<(&'static str, String)> {
    let (org, team) = (acme(), id("app"));
    let since = agency_proto::Timestamp::parse("2026-11-01T00:00:00Z").unwrap();
    vec![
        ("view", routes::view(&org, &team)),
        ("requests-in-talk", routes::requests_in_talk(&org, &team)),
        ("usage", routes::usage(&org, &team, 7)),
        ("activity", routes::activity(&org, &team, &since, 10)),
        ("evaluation", routes::evaluation(&org, &team, 7)),
        ("effort", routes::effort(&org, &team, 7)),
        ("tickets", routes::tickets(&org, &team)),
        ("timelines", routes::timelines(&org, &team)),
        (
            "conversations",
            routes::conversations(&org, &team, None, 500),
        ),
        (
            "agent-messages/{id}",
            routes::agent_message(&org, &team, &waiting_message().id),
        ),
        (
            "agent-message-copies",
            routes::agent_message_copies(&org, &team),
        ),
    ]
}

/// alice's org, moved to units, with `bob` marked as an account that only hosts teams and `carol` a member.
async fn org_with_a_node_account() -> (Running, Running, Running) {
    let (alice, bob, carol, _) = org_with_a_node_account_and_usage().await;
    (alice, bob, carol)
}

/// The usage of alice's team `app` for the week of 2026-11-23: what the budget counts, by name in the runtime.
fn usage(memory: &Mutex<agency_adapters::memory::MemoryRuntimeState>) {
    memory.lock().unwrap().usage = Some(
        serde_json::from_value(serde_json::json!({
            "org": "acme", "team": "app", "days": 7, "generatedAt": "2026-11-24T12:00:00Z",
            "byDay": [
                { "date": "2026-11-23", "costUsd": { "agent": 100.0, "person": 20.0 } },
                { "date": "2026-11-24", "costUsd": { "agent": 50.0 } }
            ],
            "byPerson": [
                { "person": "agent", "costUsd": 150.0,
                  "tokens": { "input": 1, "output": 2, "cacheRead": 3, "cacheWrite": 4 } },
                { "person": "person", "costUsd": 20.0,
                  "tokens": { "input": 1, "output": 2, "cacheRead": 3, "cacheWrite": 4 } }
            ]
        }))
        .unwrap(),
    );
}

async fn org_with_a_node_account_and_usage() -> (
    Running,
    Running,
    Running,
    Arc<Mutex<agency_adapters::memory::MemoryRuntimeState>>,
) {
    let (alice, memory) = alice().await;
    usage(&memory);
    let bob = joined_as(&alice, "bob").await;
    let carol = joined_as(&alice, "carol").await;
    orgs::amend(&alice.node, &acme(), |body| {
        *body = lift(body).map_err(Error::bad_request)?;
        Ok(())
    })
    .unwrap();
    node_accounts::set_node(&alice.node, &acme(), &id("bob"), true).unwrap();
    (alice, bob, carol, memory)
}

#[tokio::test]
async fn a_node_account_is_refused_what_a_team_holds_as_a_stranger_is() {
    let (alice, bob, _) = org_with_a_node_account().await;
    for (what, path) in team_reads()
        .into_iter()
        .filter(|(what, _)| REFUSED_TO_A_NODE_ACCOUNT.contains(what))
    {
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
    let of_members = team_reads()
        .into_iter()
        .skip(1)
        .filter(|(what, _)| !READ_BY_THE_ROOT_ONLY.contains(what));
    for (what, path) in of_members {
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

/// An agent message an agent of `app` wrote to an agent of `web`, which alice's node keeps until web's node takes it.
fn waiting_message() -> agency_proto::agent_message::MessageFromAgent {
    agency_proto::agent_message::MessageFromAgent {
        id: agency_proto::EnvelopeId::from_bytes([5; 16]),
        org: acme(),
        team: id("web"),
        to: "author".into(),
        from_team: id("app"),
        from: "reviewer".into(),
        text: "Line 40 drops the error.".into(),
        in_reply_to: None,
        at: "2026-11-24T12:00:00Z".into(),
    }
}

#[tokio::test]
async fn a_node_account_reads_back_an_agent_message_to_take_it() {
    let (alice, bob, _) = org_with_a_node_account().await;
    let mut message = waiting_message();
    message.at = alice.node.now_text();
    let record = agency_core::agent_messages::SentRecord {
        agent_key: None,
        message: message.clone(),
        state: agency_core::agent_messages::SentState::Queued,
        reason: None,
        told_at: None,
        tries: 0,
    };
    alice
        .node
        .store()
        .save_agent_messages_sent(&acme(), &[record])
        .unwrap();
    let path = routes::agent_message(&acme(), &id("app"), &message.id);
    let (status, answer) = read(&alice, &bob, "bob", &path).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["text"], "Line 40 drops the error.");
}

#[tokio::test]
async fn a_node_that_is_an_account_only_hosting_teams_does_not_read_the_teams_on_other_nodes() {
    let (alice, bob, carol) = org_with_a_node_account().await;
    let current = alice.node.store().load_org(&acme()).unwrap().unwrap();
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
        carol
            .node
            .store()
            .load_replica(&org, &team)
            .unwrap()
            .is_some(),
        "a person's node reads the team on another node"
    );

    // The node account's reads would be refused, so its node does not make them, and keeps no failing replica.
    let _ = agency_core::views::refresh_now(&bob.node).await;
    assert!(
        bob.node
            .store()
            .load_replica(&org, &team)
            .unwrap()
            .is_none(),
        "an account that only hosts teams reads no team's view"
    );
    assert_eq!(
        agency_core::views::waiting_lines(&bob.node).unwrap(),
        Vec::<String>::new()
    );
}

#[test]
fn every_team_read_route_is_decided_for_a_node_account() {
    // The routes of the federation router that read what a team holds, from its source. The path is matched wherever
    // it stands, since rustfmt puts a long route's path on a line of its own, and every occurrence of the prefix is
    // accounted for, so that a route written some other way is not skipped.
    const PREFIX: &str = "\"/fed/v1/teams/";
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../agency-adapters/src/server.rs"),
    )
    .unwrap();
    let mut routes = vec![];
    for (at, _) in source.match_indices(PREFIX) {
        let literal = &source[at + 1..];
        let path = &literal[..literal.find('"').expect("a path literal ends")];
        let name = path
            .strip_prefix("/fed/v1/teams/{org}/{team}/")
            .unwrap_or_else(|| {
                panic!("{path} is a teams route of a shape this test does not read")
            });
        // The registration after the path, up to the next route: is it read with GET?
        let after = &literal[path.len()..];
        let registration = &after[..after.find(".route(").unwrap_or(after.len())];
        routes.push((name, registration.contains("get(")));
    }
    assert_eq!(
        routes.len(),
        source.matches(PREFIX).count(),
        "every path of a team's route in server.rs is read"
    );
    let mut found: Vec<&str> = routes
        .iter()
        .filter(|(_, is_get)| *is_get)
        .map(|(name, _)| *name)
        .collect();
    found.sort_unstable();
    let mut decided: Vec<&str> = REFUSED_TO_A_NODE_ACCOUNT
        .iter()
        .copied()
        .chain(READ_BY_A_NODE_ACCOUNT.iter().map(|(name, _)| *name))
        .collect();
    decided.sort_unstable();
    assert!(!found.is_empty(), "the routes are read from server.rs");
    assert_eq!(
        found, decided,
        "a GET route of a team's data is either refused to an account of kind node (`verify_team_read_once`) or \
         read by it with a reason, and listed above"
    );
    let tested: Vec<&str> = team_reads().into_iter().map(|(name, _)| name).collect();
    for name in decided {
        assert!(tested.contains(&name), "{name} has a read in `team_reads`");
    }
}

#[tokio::test]
async fn a_node_account_reads_the_cost_of_a_team_and_no_more() {
    let (alice, bob, carol, _) = org_with_a_node_account_and_usage().await;
    let path = routes::usage(&acme(), &id("app"), 7);

    let (status, answer) = read(&alice, &bob, "bob", &path).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(
        answer["byPerson"],
        serde_json::json!([]),
        "no who, no tokens: {answer}"
    );
    let days = answer["byDay"].as_array().unwrap();
    assert_eq!(days.len(), 2);
    assert_eq!(days[0]["costUsd"], serde_json::json!({ "total": 120.0 }));
    assert_eq!(days[1]["costUsd"], serde_json::json!({ "total": 50.0 }));

    let (status, answer) = read(&alice, &carol, "carol", &path).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(
        answer["byPerson"].as_array().unwrap().len(),
        2,
        "a member reads who"
    );
    assert_eq!(answer["byDay"][0]["costUsd"]["agent"], 100.0);
}

#[tokio::test]
async fn the_budget_a_node_account_enforces_counts_what_a_team_on_another_node_spent() {
    use agency_adapters::budget::budget_status;
    use agency_core::departments::plan_team;
    use agency_proto::org::{Allocation, TeamPlan};
    let (alice, bob, _, _) = org_with_a_node_account_and_usage().await;
    let plan = TeamPlan::new(
        Allocation {
            new_feature: 100,
            improvement: 0,
            maintenance: 0,
            debt: 0,
            incident: 0,
        },
        200,
    );
    plan_team(&alice.node, &acme(), &id("app"), Some(plan)).unwrap();
    let current = alice.node.store().load_org(&acme()).unwrap().unwrap();
    agency_core::orgs::catch_up(&bob.node, &alice.url(), &acme(), current.body.version)
        .await
        .unwrap();
    agency_core::orgs::receive(&bob.node, current)
        .await
        .unwrap();

    // bob's node only hosts teams for this org, and the team `app` runs on alice's node.
    let status = budget_status(&bob.node, &acme(), &id("app")).await.unwrap();
    assert!(
        !status.org.partial,
        "the spend of the team on another node is read: {status:?}"
    );
    assert_eq!(status.org.spent_usd, 170.0, "{status:?}");
    assert_eq!(status.org.cap_usd, Some(200));
}
