//! A team whose runtime does not answer holds the conversation list for one team's wait (`LIST_WAIT`), not one wait per
//! team: the teams are read at once, the list has what arrived, and the slow teams are listed as unavailable now.
mod common;

use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::conversations::LIST_WAIT;
use agency_proto::org::TeamPlace;
use common::talk::ready;
use common::{body, get, id, Running, TOKEN};
use reqwest::StatusCode;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

/// Places a team of acme on alice's own node, run by the node's runtime.
fn team_here(alice: &Running, team: &str) {
    alice
        .node
        .update_config(|config| {
            let command = RuntimeCommand::of(vec!["/nonexistent".into()]);
            config
                .teams
                .push(HostedTeam::new(id("acme"), id(team), id("alice"), command))
        })
        .unwrap();
    let place = TeamPlace::new(id(team), team, alice.url());
    agency_core::orgs::add_team(&alice.node, &id("acme"), place).unwrap();
}

async fn list(alice: &Running) -> (StatusCode, Value) {
    body(
        get(alice, "/api/conversations")
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await
}

#[tokio::test]
async fn teams_whose_runtime_never_answers_hold_the_list_for_one_wait_and_are_listed_as_unavailable(
) {
    let (alice, memory, _) = ready().await;
    team_here(&alice, "web");
    team_here(&alice, "ops");
    memory.lock().unwrap().views_stalled = vec![id("web"), id("ops")];
    let started = Instant::now();
    let (status, list) = list(&alice).await;
    let took = started.elapsed();
    assert_eq!(status, StatusCode::OK, "{list}");
    assert!(
        took >= LIST_WAIT && took < LIST_WAIT + Duration::from_secs(3),
        "two silent teams cost one wait, read at once: {took:?}"
    );
    let agents = list["agents"].as_array().unwrap();
    assert_eq!(agents.len(), 1, "the team that answered: {list}");
    assert_eq!(agents[0]["team"], "app");
    assert_eq!(agents[0]["talkWith"], "lead");
    let mut unavailable = list["unavailable"].as_array().unwrap().clone();
    unavailable.sort_by_key(|team| team["team"].as_str().unwrap().to_owned());
    assert_eq!(
        unavailable,
        vec![
            json!({ "org": "acme", "team": "ops" }),
            json!({ "org": "acme", "team": "web" })
        ]
    );
}
