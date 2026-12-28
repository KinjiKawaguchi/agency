//! What this node last read of a team on another node (`replicas/<org>/<team>.json`) is read whole or the read fails
//! (agency#2905): a replica that cannot be read is never taken for one that was never made, so an answer that shows the
//! team says it could not be read, and the node's own read of the team is what puts a replica back.
mod common;

use agency_core::client::{me, team_snapshot};
use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::conversations::{agent_label, conversation_list};
use agency_core::decisions::DecisionNote;
use agency_core::departments::plan_team;
use agency_core::devices::DeviceSigner;
use agency_core::kept::keep_signed;
use agency_core::kpis;
use agency_core::orgs;
use agency_core::outbox::deliver_due;
use agency_core::push::notify_waiting;
use agency_core::signed_decisions::decide_with_device;
use agency_core::views::{refresh, waiting_lines};
use agency_proto::org::{Allocation, TeamPlace, TeamPlan};
use agency_proto::outcome::{GoodWhen, Kpi, KpiKind, KpiUnit};
use agency_proto::{AccountKey, Envelope, EnvelopeId, EnvelopeKind, Kind, Signed};
use common::{alice, answer, body, device, get, id, joined_bob, put_org_in_units, Running};
use serde_json::json;

const FILE: &str = "replicas/acme/far.json";
const SPOILED: &str = "{ not a replica of anything";

/// Alice's node with the team `far` on bob's, read once (bob stays up, and the node he runs on is returned with it).
async fn node_with_a_read_team() -> (Running, Running) {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    bob.node
        .update_config(|config| {
            let runtime = RuntimeCommand::of(vec!["/nonexistent".into()]);
            config
                .teams
                .push(HostedTeam::new(id("acme"), id("far"), id("alice"), runtime));
        })
        .unwrap();
    orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id("far"), "far", bob.url()),
    )
    .unwrap();
    deliver_due(&alice.node).await.unwrap();
    refresh(&alice.node).await.unwrap();
    let replica = alice
        .node
        .store()
        .load_replica(&id("acme"), &id("far"))
        .unwrap();
    assert!(
        replica.is_some_and(|replica| replica.view.is_some()),
        "the read left a replica with a view"
    );
    (alice, bob)
}

fn spoil(running: &Running) {
    std::fs::write(running.data_dir().join(FILE), SPOILED).unwrap();
}

fn says_it_could_not_be_read(words: &str) {
    assert!(
        words.contains("far.json of this node could not be read"),
        "{words}"
    );
    assert!(
        !words.contains("not a replica"),
        "what it holds is not in it: {words}"
    );
}

#[tokio::test]
async fn a_replica_is_none_when_there_is_none_and_an_error_when_it_cannot_be_read() {
    let (alice, _bob) = node_with_a_read_team().await;
    let store = alice.node.store();
    assert!(store
        .load_replica(&id("acme"), &id("far"))
        .unwrap()
        .is_some());
    assert!(store
        .load_replica(&id("acme"), &id("nobody"))
        .unwrap()
        .is_none());
    spoil(&alice);
    says_it_could_not_be_read(
        &store
            .load_replica(&id("acme"), &id("far"))
            .unwrap_err()
            .message,
    );
}

#[tokio::test]
async fn an_answer_that_shows_the_team_says_the_replica_could_not_be_read() {
    let (alice, _bob) = node_with_a_read_team().await;
    spoil(&alice);
    says_it_could_not_be_read(&me(&alice.node).unwrap_err().message);
    let snapshot = team_snapshot(&alice.node, &id("acme"), &id("far")).await;
    says_it_could_not_be_read(&snapshot.unwrap_err().message);
    let list = conversation_list(&alice.node).await.unwrap();
    assert!(
        list.unavailable.iter().any(|one| one.team == id("far")),
        "its agents are not known now: {list:?}"
    );
    let waiting = waiting_lines(&alice.node).unwrap();
    assert!(
        waiting
            .iter()
            .any(|line| line.starts_with("Team acme/far: far.json of this node could not be read")),
        "{waiting:?}"
    );
}

#[tokio::test]
async fn the_nodes_own_read_of_the_team_puts_a_replica_back_at_once() {
    let (alice, _bob) = node_with_a_read_team().await;
    spoil(&alice);
    refresh(&alice.node).await.unwrap();
    let replica = alice
        .node
        .store()
        .load_replica(&id("acme"), &id("far"))
        .unwrap()
        .unwrap();
    assert!(
        replica.view.is_some() && replica.error.is_none(),
        "read again: {replica:?}"
    );
}

#[tokio::test]
async fn a_pass_of_notices_fails_and_tells_nothing_while_a_replica_cannot_be_read() {
    let (alice, _bob) = node_with_a_read_team().await;
    spoil(&alice);
    says_it_could_not_be_read(&notify_waiting(&alice.node).await.unwrap_err().message);
}

#[tokio::test]
async fn the_chart_and_the_readings_fail_while_a_replica_cannot_be_read() {
    let (alice, bob) = node_with_a_read_team().await;
    let kpi = Kpi {
        id: id("activation"),
        label: "Activation".into(),
        kind: KpiKind::Product,
        unit: KpiUnit::Percent,
        good_when: GoodWhen::Higher,
        shown_to_teams: false,
    };
    kpis::add(&alice.node, &id("acme"), kpi).unwrap();
    let allocation = Allocation {
        new_feature: 40,
        improvement: 20,
        maintenance: 20,
        debt: 15,
        incident: 5,
    };
    plan_team(
        &alice.node,
        &id("acme"),
        &id("far"),
        Some(TeamPlan::new(allocation, 500)),
    )
    .unwrap();
    kpis::aim(
        &alice.node,
        &id("acme"),
        &id("far"),
        "far#1".into(),
        &id("activation"),
    )
    .unwrap();
    spoil(&alice);
    let (status, answer) = body(
        get(&alice, "/api/orgs/acme/outcomes/readings")
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, 500, "{answer}");
    says_it_could_not_be_read(&answer.to_string());

    put_org_in_units(
        &alice,
        json!([
            { "id": "product", "label": "Product" },
            { "id": "far", "label": "Far", "parent": "product", "team": { "node": bob.url() } },
        ]),
        json!([]),
        &[],
        "product",
    );
    let (status, answer) = body(get(&alice, "/api/orgs/acme/chart").send().await.unwrap()).await;
    assert_eq!(status, 500, "{answer}");
}

#[tokio::test]
async fn a_label_for_a_notice_is_none_when_the_replica_cannot_be_read() {
    let (alice, _bob) = node_with_a_read_team().await;
    spoil(&alice);
    assert_eq!(
        agent_label(&alice.node, &id("acme"), &id("far"), "lead").await,
        None
    );
}

/// An answer to `r-1` of the team `far`, signed by `key` (a device of alice's account), made now.
fn answer_for_far(running: &Running, key: &AccountKey) -> Signed<Envelope> {
    answer_for(running, key, "far")
}

/// An answer to `r-1` of `team`, signed by `key` (a device of alice's account), made now.
fn answer_for(running: &Running, key: &AccountKey, team: &str) -> Signed<Envelope> {
    let body = Envelope {
        id: EnvelopeId::from_bytes([9; 16]),
        kind: EnvelopeKind::Answer,
        org: id("acme"),
        team: id(team),
        target: "r-1".into(),
        payload: answer("yes"),
        account: running.node.account(),
        at: running.node.now_text(),
    };
    Signed::sign(Kind::Envelope, body, key.public().device_id(), key).unwrap()
}

#[tokio::test]
async fn a_decision_for_the_team_is_not_kept_while_its_replica_cannot_be_read() {
    let (alice, _bob) = node_with_a_read_team().await;
    let key = device(&alice).await;
    spoil(&alice);
    let device_id = key.public().device_id();
    let signer = DeviceSigner {
        id: &device_id,
        key: &key,
    };
    let sent = decide_with_device(
        &alice.node,
        signer,
        &id("acme"),
        &id("far"),
        EnvelopeKind::Answer,
        "r-1".into(),
        answer("yes"),
    )
    .await;
    says_it_could_not_be_read(&sent.unwrap_err().message);
    let kept = keep_signed(
        &alice.node,
        &id("alice"),
        &id("acme"),
        &id("far"),
        answer_for_far(&alice, &key),
        DecisionNote::default(),
    );
    says_it_could_not_be_read(&kept.unwrap_err().message);
    assert!(
        alice.node.store().recent_decisions(10).unwrap().is_empty(),
        "nothing was logged"
    );
}

/// A team that runs here is answered by its runtime, not by what this node read of it elsewhere: a replica left from when
/// it ran on another node, even one that cannot be read, is not read when a decision for it is kept.
#[tokio::test]
async fn a_decision_for_a_team_on_this_node_is_kept_without_reading_a_replica_of_it() {
    let (alice, _) = alice().await;
    let key = device(&alice).await;
    std::fs::create_dir_all(alice.data_dir().join("replicas/acme")).unwrap();
    std::fs::write(alice.data_dir().join("replicas/acme/app.json"), SPOILED).unwrap();
    let kept = keep_signed(
        &alice.node,
        &id("alice"),
        &id("acme"),
        &id("app"),
        answer_for(&alice, &key, "app"),
        DecisionNote::default(),
    );
    assert!(kept.is_ok(), "{:?}", kept.err().map(|why| why.message));
}
