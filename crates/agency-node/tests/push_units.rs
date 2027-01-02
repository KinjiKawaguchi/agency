//! The owner is told when an agent's unit key signed a version the root's node took (agency#2024): once for each unit,
//! hour and kind (a version that removes something is a notice of its own), in the node's words from the difference and
//! never the agent's, and only to a token that names the kind. The first pass of a node that has not told of agents'
//! versions yet records the ones that are there and tells nothing old. A version held for the owner is told in the same
//! words, by the token that wants what waits for the root key.
mod common;

use agency_adapters::memory::MemoryRuntimeState;
use agency_core::config::PushConfig;
use agency_core::held_approvals;
use agency_core::notice::{Notice, NoticeKind};
use agency_core::pending_root::{self, RootChange, SigningMark, UsedApproval};
use agency_core::push::notify_waiting;
use agency_node::background::{push, UnreadVersions};
use agency_proto::agent_unit_keys::AgentDelegation;
use agency_proto::clock::Duration;
use agency_proto::org::{OrgDefinition, Person, SignedOrg, TeamPlace};
use agency_proto::org_units::Agent;
use agency_proto::seat::Seat;
use agency_proto::{AccountKey, Signed};
use common::agent_unit::{agent_key, current, delegated_over, delegated_with};
use common::{body, id, post, Running, TOKEN};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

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

/// `with_a_held_version`, with the team `app` on alice's node and the memory its runtime keeps its requests in.
async fn with_a_held_version_and_a_team() -> (Running, Arc<Mutex<MemoryRuntimeState>>) {
    let (alice, memory) = common::alice().await;
    let limited = |delegation: AgentDelegation| delegation.with_limits(10, 50, 2, 5);
    let (alice, _bob) = delegated_over(alice, limited).await;
    let app = TeamPlace::new(id("app"), "app", alice.node.config().url.clone());
    agency_core::orgs::add_team(&alice.node, &id("acme"), app).unwrap();
    hold_a_version(&alice).await;
    (alice, memory)
}

fn ask(memory: &Mutex<MemoryRuntimeState>, request: &str) {
    let asked = (request.to_owned(), "Ship it?".to_owned());
    memory.lock().unwrap().requests.push(asked);
}

fn requests_sent(running: &Running) -> Vec<String> {
    sent(running)
        .into_iter()
        .filter_map(|(_, notice)| match notice.kind {
            NoticeKind::Request { request, .. } => Some(request),
            _ => None,
        })
        .collect()
}

/// The lines of the log that name `version` as one that cannot be read.
fn said_unreadable(running: &Running, version: u64) -> Vec<String> {
    let log = std::fs::read_to_string(running.data_dir().join("logs/node.jsonl")).unwrap();
    let line = format!("version {version} of the org acme cannot be read");
    log.lines()
        .filter(|one| one.contains(&line))
        .map(str::to_owned)
        .collect()
}

/// A version among the newest ones that cannot be read keeps back the words of the change that is held over it, and what an
/// agent changed in the version after it, and nothing else: a request is told. The log names the version once.
#[tokio::test]
async fn a_version_that_cannot_be_read_keeps_back_no_other_notice_and_is_named_once_in_the_log() {
    let (alice, memory) = with_a_held_version_and_a_team().await;
    agent_version(&alice, add("w1")).await;
    let unread = current(&alice).body.version - 1;
    std::fs::write(signed_after(&alice), "{").unwrap();
    let last = Arc::new(UnreadVersions::default());
    for request in ["r-2", "r-3"] {
        ask(&memory, request);
        push(alice.node.clone(), alice.logger(), last.clone()).await;
    }
    assert_eq!(requests_sent(&alice), ["r-2", "r-3"]);
    assert_eq!(held_sent(&alice), [None]);
    assert!(units_sent(&alice).is_empty(), "{:?}", units_sent(&alice));
    let said = said_unreadable(&alice, unread);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("\"level\":\"error\""), "{said:?}");
}

/// A read that failed keeps the words back for now: the notice that only says that a change waits leaves the whole one to
/// come, once, and never comes after it. The log names the version each time it is found unreadable anew.
#[tokio::test]
async fn the_whole_notice_follows_once_the_version_can_be_read_again() {
    let alice = with_a_held_version().await;
    agent_version(&alice, add("w1")).await;
    let (path, version) = (signed_after(&alice), current(&alice).body.version - 1);
    let written = std::fs::read(&path).unwrap();
    let last = Arc::new(UnreadVersions::default());
    let whole = Some(HELD.to_owned());
    let broken = b"{".to_vec();
    for (file, told) in [
        (&broken, vec![None]),
        (&broken, vec![None]),
        (&written, vec![None, whole.clone()]),
        (&broken, vec![None, whole.clone()]),
        (&written, vec![None, whole.clone()]),
    ] {
        std::fs::write(&path, file).unwrap();
        push(alice.node.clone(), alice.logger(), last.clone()).await;
        assert_eq!(held_sent(&alice), told);
    }
    let ids: Vec<String> = sent(&alice)
        .into_iter()
        .filter(|(_, notice)| matches!(notice.kind, NoticeKind::RootChange { .. }))
        .map(|(_, notice)| notice.collapse_id())
        .collect();
    assert_eq!(ids[0], ids[1], "the whole one takes the place of the other");
    assert_eq!(said_unreadable(&alice, version).len(), 2);
}

/// The version that a held change was signed after, and the one its signing mark names, are named in the log also when they
/// are none of the newest ones, which the notices of an agent's versions read.
#[tokio::test]
async fn an_unreadable_version_that_only_a_held_change_rests_on_is_named_in_the_log() {
    let alice = with_a_held_version().await;
    let mut one = alice.node.store().pending_roots().unwrap().remove(0);
    let RootChange::Unit { held, .. } = &mut one.change else {
        panic!("no version of an agent: {one:?}");
    };
    held.body.version = 1000;
    alice.node.store().put_pending_root(&one).unwrap();
    for version in ["000999", "002000"] {
        let kept = format!("orgs/acme.history/{version}.json");
        std::fs::write(alice.data_dir().join(kept), "{").unwrap();
    }
    push(alice.node.clone(), alice.logger(), Arc::default()).await;
    assert_eq!(held_sent(&alice), [None]);
    assert_eq!(said_unreadable(&alice, 999).len(), 1);
    one.signing = Some(SigningMark {
        version: 2000,
        digest: "0".repeat(64),
    });
    alice.node.store().put_pending_root(&one).unwrap();
    push(alice.node.clone(), alice.logger(), Arc::default()).await;
    assert_eq!(said_unreadable(&alice, 2000).len(), 1);
}

/// The whole notice that a phone did not take is tried again once the version can be read, and not forgotten meanwhile.
#[tokio::test]
async fn a_whole_notice_to_try_again_waits_while_the_version_cannot_be_read() {
    let alice = with_a_held_version().await;
    agent_version(&alice, add("w1")).await;
    let refuse = |is_refusing: bool| alice.notifier.0.lock().unwrap().failing = is_refusing;
    refuse(true);
    notify_waiting(&alice.node).await.unwrap();
    refuse(false);
    let path = signed_after(&alice);
    let written = std::fs::read(&path).unwrap();
    std::fs::write(&path, "{").unwrap();
    notify_waiting(&alice.node).await.unwrap();
    assert!(held_sent(&alice).is_empty(), "{:?}", held_sent(&alice));
    std::fs::write(&path, written).unwrap();
    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(held_sent(&alice), [Some(HELD.to_owned())]);
}

/// A change whose signing was begun in a version that cannot be read may wait or be signed: that it may have been signed on
/// an approval is told, which of the two is told once the version can be read, every other notice goes out, and no list that a person reads leaves the change out.
#[tokio::test]
async fn a_change_that_may_be_signed_in_an_unreadable_version_keeps_back_no_other_notice() {
    for is_signed in [false, true] {
        let (alice, memory) = with_a_held_version_and_a_team().await;
        let node = &alice.node;
        let newest = current(&alice);
        let version = newest.body.version;
        let mut held = node.store().pending_roots().unwrap().remove(0);
        let digest = if is_signed {
            newest.digest()
        } else {
            "0".repeat(64)
        };
        held.signing = Some(SigningMark { version, digest });
        held.approvals = vec![UsedApproval {
            once: "once".to_owned(),
            device: id("phone"),
            version,
        }];
        node.store().put_pending_root(&held).unwrap();
        let kept = format!("orgs/acme.history/{version:06}.json");
        let path = alice.data_dir().join(kept);
        let written = std::fs::read(&path).unwrap();
        std::fs::write(&path, "{").unwrap();
        ask(&memory, "r-2");
        let last = Arc::new(UnreadVersions::default());
        push(node.clone(), alice.logger(), last.clone()).await;
        assert_eq!(requests_sent(&alice), ["r-2"]);
        assert!(held_sent(&alice).is_empty(), "{:?}", held_sent(&alice));
        assert_eq!(approved_sent(&alice), [(version, false)]);
        assert_eq!(said_unreadable(&alice, version).len(), 1);
        assert!(pending_root::waiting(node).is_err());
        assert!(held_approvals::used(node).is_err());
        std::fs::write(&path, written).unwrap();
        push(node.clone(), alice.logger(), last).await;
        let (waits, signed) = if is_signed {
            (vec![], vec![(version, false), (version, true)])
        } else {
            (vec![Some(HELD.to_owned())], vec![(version, false)])
        };
        assert_eq!(held_sent(&alice), waits);
        assert_eq!(approved_sent(&alice), signed);
    }
}

/// The version that each notice of a change signed on a device's approval names, and whether it knew that it was signed.
fn approved_sent(running: &Running) -> Vec<(u64, bool)> {
    sent(running)
        .into_iter()
        .filter_map(|(_, notice)| match notice.kind {
            NoticeKind::RootApproved {
                version, is_known, ..
            } => Some((version, is_known)),
            _ => None,
        })
        .collect()
}
