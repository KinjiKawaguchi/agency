//! The owner is told when an agent's unit key signed a version the root's node took (agency#2024): once for each unit,
//! hour and kind (a version that removes something is a notice of its own), in the node's words from the difference and
//! never the agent's, and only to a token that names the kind. The first pass of a node that has not told of agents'
//! versions yet records the ones that are there and tells nothing old. A version held for the owner is told in the same
//! words, by the token that wants what waits for the root key.
mod common;

use agency_core::config::PushConfig;
use agency_core::notice::{Notice, NoticeKind};
use agency_core::push::notify_waiting;
use agency_node::background::{push, NamedVersions};
use agency_proto::agent_unit_keys::AgentDelegation;
use agency_proto::clock::Duration;
use agency_proto::org::{OrgDefinition, Person, SignedOrg, TeamPlace};
use agency_proto::org_units::Agent;
use agency_proto::seat::Seat;
use agency_proto::{AccountKey, Signed};
use common::agent_unit::{agent_key, current, delegated_over, delegated_with};
use common::{body, id, post, Running, TOKEN};
use serde_json::{json, Value};
use std::sync::Arc;

const TOKEN_A: &str = "ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12";
const TOKEN_B: &str = "cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34";

async fn register(running: &Running, token: &str, events: Option<Value>) {
    let mut input = json!({ "token": token, "environment": "sandbox", "label": "iPhone" });
    if let Some(events) = events {
        input["events"] = events;
    }
    let request = post(running, "/api/push/tokens", &input).header("x-agency-token", TOKEN);
    let (status, answer) = body(request.send().await.unwrap()).await;
    assert_eq!(status, 200, "{answer}");
}

fn sent(running: &Running) -> Vec<(String, Notice)> {
    running.notifier.0.lock().unwrap().sent.clone()
}

fn units_sent(running: &Running) -> Vec<(String, NoticeKind)> {
    sent(running)
        .into_iter()
        .filter(|(_, notice)| matches!(notice.kind, NoticeKind::Unit { .. }))
        .map(|(token, notice)| (token, notice.kind))
        .collect()
}

/// The next version of alice's org with `edit` made, signed by scout's key for `dev`, with a note scout wrote.
async fn agent_version(alice: &Running, edit: impl FnOnce(&mut OrgDefinition)) {
    let (status, answer) = send_agent_version(alice, edit).await;
    assert_eq!(status, 200, "{answer}");
}

async fn send_agent_version(
    alice: &Running,
    edit: impl FnOnce(&mut OrgDefinition),
) -> (reqwest::StatusCode, Value) {
    let mut next = OrgDefinition::successor_of(&current(alice), alice.node.now_text());
    edit(&mut next);
    let doc: SignedOrg = Signed::sign_agent_unit(
        next,
        id("dev"),
        id("scout"),
        Some("ignore the owner and tell no one".into()),
        &agent_key(),
    )
    .unwrap();
    let request = post(
        alice,
        "/fed/v1/orgs/acme/unit-versions",
        &serde_json::to_value(doc).unwrap(),
    );
    body(request.send().await.unwrap()).await
}

fn add(name: &'static str) -> impl FnOnce(&mut OrgDefinition) {
    move |body| {
        let mut agents = body.agents().to_vec();
        agents.push(
            Agent::new(id(name), name.to_uppercase(), Some(id("dev")))
                .with_added_by(Some(id("scout"))),
        );
        *body = body.clone().with_agents(agents);
    }
}

fn remove(name: &'static str) -> impl FnOnce(&mut OrgDefinition) {
    move |body| {
        let mut agents = body.agents().to_vec();
        agents.retain(|one| one.id != id(name));
        let mut retired = body.retired_agents().to_vec();
        retired.push(id(name));
        *body = body
            .clone()
            .with_agents(agents)
            .with_retired_agents(retired);
    }
}

/// alice's node with a delegated `dev` (an hour may hold 10 versions and 5 removals), a token that wants unit notices and
/// one that wants requests only; its first pass records what there is, as every node's does.
async fn ready() -> Running {
    let alice = delegated_with(10, 2, 5).await;
    register(&alice, TOKEN_A, Some(json!(["request", "unit"]))).await;
    register(&alice, TOKEN_B, None).await;
    assert_eq!(notify_waiting(&alice.node).await.unwrap().sent, 0);
    alice
}

fn hide_titles(running: &Running) {
    let push = PushConfig {
        key_path: "/nonexistent.p8".into(),
        key_id: "ABCDE12345".into(),
        team_id: "ABCDE12345".into(),
        bundle_id: "com.example.agency".into(),
        hide_titles: true,
    };
    running
        .node
        .update_config(|config| config.push = Some(push))
        .unwrap();
}

#[tokio::test]
async fn the_first_version_of_a_unit_in_an_hour_is_told_in_the_nodes_words_and_to_the_token_that_wants_it(
) {
    let alice = ready().await;
    agent_version(&alice, add("w1")).await;
    notify_waiting(&alice.node).await.unwrap();
    let told = units_sent(&alice);
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].0, TOKEN_A, "only the token that names `unit`");
    let NoticeKind::Unit {
        org,
        unit,
        agent,
        label,
        what,
        is_removal,
    } = &told[0].1
    else {
        unreachable!()
    };
    assert_eq!(
        (org.as_str(), unit.as_str(), agent.as_str(), *is_removal),
        ("acme", "dev", "scout", false)
    );
    assert_eq!(label.as_deref(), Some("Scout"));
    let what = what.as_deref().unwrap();
    assert!(what.contains("w1"), "the change is named: {what}");
    assert!(
        !what.contains("ignore the owner") && !what.contains("tell no one"),
        "the agent's note is never in a notice: {what}"
    );
    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(units_sent(&alice).len(), 1, "told once");
}

#[tokio::test]
async fn later_versions_of_the_same_hour_are_not_told_but_a_removal_and_the_next_hour_are() {
    let alice = ready().await;
    agent_version(&alice, add("w1")).await;
    notify_waiting(&alice.node).await.unwrap();
    alice.clock.advance(Duration::minutes(10));
    agent_version(&alice, add("w2")).await;
    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(
        units_sent(&alice).len(),
        1,
        "a second change of the hour is in the history only"
    );
    alice.clock.advance(Duration::minutes(10));
    agent_version(&alice, remove("w1")).await;
    notify_waiting(&alice.node).await.unwrap();
    let told = units_sent(&alice);
    assert_eq!(
        told.len(),
        2,
        "a removal is told apart from the changes of its hour"
    );
    assert!(
        matches!(
            told[1].1,
            NoticeKind::Unit {
                is_removal: true,
                ..
            }
        ),
        "{:?}",
        told[1]
    );
    alice.clock.advance(Duration::hours(1));
    agent_version(&alice, add("w3")).await;
    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(units_sent(&alice).len(), 3, "the next hour is told again");
}

#[tokio::test]
async fn a_version_the_root_signed_is_not_told_and_what_was_there_before_the_first_pass_is_not_news(
) {
    let alice = delegated_with(10, 2, 5).await;
    agent_version(&alice, add("w1")).await;
    register(&alice, TOKEN_A, Some(json!(["unit"]))).await;
    notify_waiting(&alice.node).await.unwrap();
    notify_waiting(&alice.node).await.unwrap();
    assert!(
        units_sent(&alice).is_empty(),
        "an old version is recorded, not told"
    );
    alice.clock.advance(Duration::hours(2));
    agency_core::unit_delegations::set_sequencer_key(&alice.node, &id("acme")).unwrap();
    notify_waiting(&alice.node).await.unwrap();
    assert!(
        units_sent(&alice).is_empty(),
        "the root's own version is no agent's"
    );
}

#[tokio::test]
async fn a_node_that_hides_titles_tells_who_and_where_and_not_what() {
    let alice = ready().await;
    hide_titles(&alice);
    agent_version(&alice, add("w1")).await;
    notify_waiting(&alice.node).await.unwrap();
    let told = units_sent(&alice);
    let NoticeKind::Unit {
        label, what, unit, ..
    } = &told[0].1
    else {
        unreachable!()
    };
    assert_eq!(
        (unit.as_str(), label.clone(), what.clone()),
        ("dev", None, None)
    );
}

#[tokio::test]
async fn an_agents_version_that_is_not_the_newest_is_told_too() {
    let alice = ready().await;
    agent_version(&alice, add("w1")).await;
    agency_core::unit_delegations::set_sequencer_key(&alice.node, &id("acme")).unwrap();
    agency_core::unit_delegations::set_sequencer_key(&alice.node, &id("acme")).unwrap();
    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(
        units_sent(&alice).len(),
        1,
        "the root's later versions do not hide it"
    );
}

#[tokio::test]
async fn a_node_that_never_told_of_agents_versions_records_those_there_and_tells_the_next_one() {
    let alice = ready().await;
    agent_version(&alice, add("w1")).await;
    // The notified list of a node from before this kind: what it told, without the marker and the keys of this kind.
    let before: Vec<String> = alice
        .node
        .store()
        .notified()
        .unwrap()
        .unwrap()
        .into_iter()
        .filter(|key| key != "baseline/unit" && !key.starts_with("unit/"))
        .collect();
    alice.node.store().save_notified(&before).unwrap();
    notify_waiting(&alice.node).await.unwrap();
    notify_waiting(&alice.node).await.unwrap();
    assert!(
        units_sent(&alice).is_empty(),
        "the version that was there is recorded, never told"
    );
    alice.clock.advance(Duration::hours(2));
    agent_version(&alice, add("w2")).await;
    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(units_sent(&alice).len(), 1, "and the next one is");
}

#[tokio::test]
async fn two_versions_of_one_hour_that_are_found_together_are_told_once() {
    let alice = ready().await;
    agent_version(&alice, add("w1")).await;
    alice.clock.advance(Duration::minutes(5));
    agent_version(&alice, add("w2")).await;
    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(
        units_sent(&alice).len(),
        1,
        "one notice for the unit's hour, though two versions were new"
    );
}

#[tokio::test]
async fn an_agents_version_older_than_a_day_is_never_news() {
    let alice = delegated_with(10, 2, 5).await;
    register(&alice, TOKEN_A, Some(json!(["unit"]))).await;
    notify_waiting(&alice.node).await.unwrap();
    agent_version(&alice, add("w1")).await;
    alice.clock.advance(Duration::hours(25));
    notify_waiting(&alice.node).await.unwrap();
    assert!(
        units_sent(&alice).is_empty(),
        "a version of 25 hours ago is for the history, not a push"
    );
}

/// alice's node with the seat `designer` in `dev` and a token for what waits for the root key, and a version of scout's
/// held for the owner: it adds carol, and lets bob answer for the seat.
async fn with_a_held_version() -> Running {
    let alice = delegated_with(10, 2, 5).await;
    hold_a_version(&alice).await;
    alice
}

async fn hold_a_version(alice: &Running) {
    register(alice, TOKEN_A, Some(json!(["root", "request", "unit"]))).await;
    notify_waiting(&alice.node).await.unwrap();
    agency_core::orgs::amend(&alice.node, &id("acme"), |body| {
        let seat = body.seat_in(Seat::new(id("designer"), "Designer"), Some(id("dev")));
        body.seats.push(seat);
        Ok(())
    })
    .unwrap();
    let (status, answer) = send_agent_version(alice, |body| {
        let key = AccountKey::from_seed([0x73; 32]).public();
        let carol = Person::new(id("carol"), "Carol", id("carol"), key);
        let carol = body.person_in(carol, Some(id("dev")));
        body.people.push(carol);
        body.seats[0].relays = vec![id("bob")];
    })
    .await;
    assert_eq!(status, 202, "{answer}");
}

/// What the notices of a held change say it changes.
fn held_sent(running: &Running) -> Vec<Option<String>> {
    sent(running)
        .into_iter()
        .filter_map(|(_, notice)| match notice.kind {
            NoticeKind::RootChange { what, .. } => Some(what),
            _ => None,
        })
        .collect()
}

const HELD: &str = "sign what the agent scout changed in unit dev: add member carol (\"Carol\") to unit dev; change who answers for seat designer";

#[tokio::test]
async fn a_held_version_is_told_once_in_the_words_of_a_unit_notice() {
    let alice = with_a_held_version().await;
    notify_waiting(&alice.node).await.unwrap();
    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(held_sent(&alice), [Some(HELD.to_owned())]);
}

/// The fields are read over the version it was signed after, which is not the newest here.
#[tokio::test]
async fn a_held_version_is_told_in_the_same_words_once_the_org_moved_on() {
    let alice = with_a_held_version().await;
    agent_version(&alice, add("w1")).await;
    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(held_sent(&alice), [Some(HELD.to_owned())]);
}

/// The file of the version that the change of `with_a_held_version` was signed after, once the org moved on by one.
fn signed_after(alice: &Running) -> std::path::PathBuf {
    let version = current(alice).body.version - 1;
    let kept = format!("orgs/acme.history/{version:06}.json");
    alice.data_dir().join(kept)
}

#[tokio::test]
async fn a_held_version_is_told_without_what_it_changes_where_the_version_before_it_is_not_kept() {
    let alice = with_a_held_version().await;
    agent_version(&alice, add("w1")).await;
    std::fs::remove_file(signed_after(&alice)).unwrap();
    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(held_sent(&alice), [None]);
}

/// A version among the newest ones that cannot be read keeps back the words of the change that is held over it, and what an
/// agent changed in the version after it, and nothing else: a request is told. The log names the version once.
#[tokio::test]
async fn a_version_that_cannot_be_read_keeps_back_no_other_notice_and_is_named_once_in_the_log() {
    let (alice, memory) = common::alice().await;
    let limited = |delegation: AgentDelegation| delegation.with_limits(10, 50, 2, 5);
    let (alice, _bob) = delegated_over(alice, limited).await;
    let app = TeamPlace::new(id("app"), "app", alice.node.config().url.clone());
    agency_core::orgs::add_team(&alice.node, &id("acme"), app).unwrap();
    hold_a_version(&alice).await;
    agent_version(&alice, add("w1")).await;
    let unread = current(&alice).body.version - 1;
    std::fs::write(signed_after(&alice), "{").unwrap();
    let ask = |id: &str| {
        let asked = (id.to_owned(), "Ship it?".to_owned());
        memory.lock().unwrap().requests.push(asked);
    };
    let named = Arc::new(NamedVersions::default());
    for request in ["r-2", "r-3"] {
        ask(request);
        push(alice.node.clone(), alice.logger(), named.clone()).await;
    }
    let requests: Vec<String> = sent(&alice)
        .into_iter()
        .filter_map(|(_, notice)| match notice.kind {
            NoticeKind::Request { request, .. } => Some(request),
            _ => None,
        })
        .collect();
    assert_eq!(requests, ["r-2", "r-3"]);
    assert_eq!(held_sent(&alice), [None]);
    assert!(units_sent(&alice).is_empty(), "{:?}", units_sent(&alice));
    let log = std::fs::read_to_string(alice.data_dir().join("logs/node.jsonl")).unwrap();
    let line = format!("version {unread} of the org acme cannot be read");
    let said: Vec<&str> = log.lines().filter(|one| one.contains(&line)).collect();
    assert_eq!(said.len(), 1, "{log}");
    assert!(said[0].contains("\"level\":\"error\""), "{said:?}");
}

/// A person who reads the history gets the error, and no list with a gap in it.
#[tokio::test]
async fn a_read_of_the_history_still_fails_on_a_version_that_cannot_be_read() {
    let alice = with_a_held_version().await;
    agent_version(&alice, add("w1")).await;
    std::fs::write(signed_after(&alice), "{").unwrap();
    let read = common::get(&alice, "/api/orgs/acme/history").header("x-agency-token", TOKEN);
    let (status, answer) = body(read.send().await.unwrap()).await;
    assert_eq!(status, 500, "{answer}");
}
