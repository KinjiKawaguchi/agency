//! Which version of an org's definition each node holds (docs/protocol.md, "Convergence"): what a node says of itself to
//! a member's signed read, and the owner's view of every node of the org, with a node that holds an older version for
//! more than ten minutes late, and the state of each team.
mod common;

use agency_core::about::of_node;
use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::convergence::{CAP_REACHED, KEPT_FOR, MAX_READS, NOT_KNOWN, NO_ANSWER};
use agency_core::orgs;
use agency_core::outbox::deliver_due;
use agency_core::peer_about::refresh;
use agency_core::peer_about::PeerAbout;
use agency_proto::clock::Duration;
use agency_proto::org::TeamPlace;
use agency_proto::runtime::Describe;
use common::{alice, body, get, id, joined_bob, memory_runtime, node, Running, T0};
use reqwest::StatusCode;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

fn described() -> Describe {
    serde_json::from_value(json!({
        "runtimes": ["agency-runtime/1"],
        "ops": ["describe", "view"],
        "label": "App",
    }))
    .unwrap()
}

async fn convergence(running: &Running) -> Value {
    let (status, answer) = body(
        get(running, "/api/orgs/acme/convergence")
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer
}

/// The entry of the node at `origin`.
fn entry<'a>(answer: &'a Value, origin: &str) -> &'a Value {
    answer["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["node"]["origin"] == origin)
        .unwrap_or_else(|| panic!("no entry for {origin} in {answer}"))
}

/// Bob's node, a member of alice's org, which runs team `web` there: the definition places it on bob's node, and bob's
/// configuration hosts it.
async fn bob_running_web(alice: &Running) -> Running {
    let bob = joined_bob(alice).await;
    bob.node
        .update_config(|config| {
            let runtime = RuntimeCommand::of(vec!["/nonexistent".into()]);
            config
                .teams
                .push(HostedTeam::new(id("acme"), id("web"), id("bob"), runtime))
        })
        .unwrap();
    orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id("web"), "web", bob.url()),
    )
    .unwrap();
    deliver_due(&alice.node).await.unwrap();
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    assert_eq!(
        bob.node
            .store()
            .load_org(&id("acme"))
            .unwrap()
            .unwrap()
            .body
            .version,
        doc.body.version,
        "bob's node took the version that placed web on it"
    );
    refresh(&alice.node, &doc.body).await.unwrap();
    bob
}

#[tokio::test]
async fn the_home_node_says_its_version_when_it_took_it_and_each_teams_state() {
    let (alice, memory) = alice().await;
    memory.lock().unwrap().node_writes.description = Some(Ok(described()));
    // A team the definition places on alice's node that her configuration does not host.
    orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id("ops"), "ops", alice.url()),
    )
    .unwrap();
    let answer = convergence(&alice).await;
    let version = alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
        .version;
    assert_eq!(answer["org"], "acme");
    assert_eq!(answer["newest"], json!({ "version": version, "since": T0 }));
    let home = &answer["nodes"][0];
    assert_eq!(home["isHome"], true);
    assert_eq!(home["state"], "read");
    assert_eq!(home["version"], version);
    assert_eq!(home["tookAt"], T0);
    assert_eq!(home["isLate"], false);
    assert_eq!(
        home["teams"],
        json!([{ "team": "app", "state": "running" }, { "team": "ops", "state": "notConfigured" }])
    );
}

#[tokio::test]
async fn a_team_whose_runtime_cannot_be_described_has_not_started() {
    let (alice, _memory) = alice().await;
    let answer = convergence(&alice).await;
    assert_eq!(
        answer["nodes"][0]["teams"],
        json!([{ "team": "app", "state": "notStarted" }])
    );
}

#[tokio::test]
async fn the_time_a_version_was_taken_is_the_first_time_it_was_kept() {
    let (alice, _memory) = alice().await;
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    alice.clock.advance(Duration::minutes(5));
    let later = agency_proto::clock::format(alice.node.now());
    alice
        .node
        .store()
        .note_version_taken(&doc.body.org, doc.body.version, &later)
        .unwrap();
    orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id("ops"), "ops", alice.url()),
    )
    .unwrap();
    let store = alice.node.store();
    let org = id("acme");
    assert_eq!(
        store
            .version_taken(&org, doc.body.version)
            .unwrap()
            .as_deref(),
        Some(T0)
    );
    assert_eq!(
        store.version_taken(&org, doc.body.version + 1).unwrap(),
        Some(later)
    );
}

#[tokio::test]
async fn a_node_that_holds_an_older_version_for_more_than_ten_minutes_is_late_until_it_takes_the_newest(
) {
    let (alice, memory) = alice().await;
    memory.lock().unwrap().node_writes.description = Some(Ok(described()));
    let mut bob = bob_running_web(&alice).await;
    let answer = convergence(&alice).await;
    let bob_entry = entry(&answer, &bob.url());
    assert_eq!(bob_entry["state"], "read", "{answer}");
    assert_eq!(bob_entry["isLate"], false);
    assert_eq!(
        bob_entry["teams"],
        json!([{ "team": "web", "state": "notStarted" }]),
        "bob's own runtime is not described; only teams of the definition are shown"
    );

    // Alice signs a version while bob's node is down: it waits in her outbox.
    bob.stop().await;
    agency_core::teams::set_label(&alice.node, &id("acme"), &id("app"), "App 2".into()).unwrap();
    deliver_due(&alice.node).await.unwrap();
    bob.start().await;
    let newest = alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
        .version;

    let advance = |by: Duration| {
        // Both clocks move, so that bob's node takes alice's signed reads as made now.
        alice.clock.advance(by);
        bob.clock.advance(by);
    };
    advance(Duration::minutes(10));
    let answer = convergence(&alice).await;
    assert_eq!(answer["newest"]["version"], newest);
    let bob_entry = entry(&answer, &bob.url());
    assert_eq!(bob_entry["version"], newest - 1, "{answer}");
    assert_eq!(
        bob_entry["isLate"], false,
        "ten minutes is not more than ten"
    );

    advance(Duration::seconds(1));
    let answer = convergence(&alice).await;
    assert_eq!(entry(&answer, &bob.url())["isLate"], true, "{answer}");
    assert_eq!(answer["nodes"][0]["isLate"], false);

    // Once the outbox reaches bob's node, it holds the newest and is not late.
    advance(Duration::minutes(10));
    deliver_due(&alice.node).await.unwrap();
    let answer = convergence(&alice).await;
    let bob_entry = entry(&answer, &bob.url());
    assert_eq!(bob_entry["version"], newest, "{answer}");
    assert_eq!(bob_entry["isLate"], false);
}

#[tokio::test]
async fn a_node_is_behind_since_the_first_version_it_missed_whatever_is_signed_after_it() {
    let (alice, _memory) = alice().await;
    let mut bob = bob_running_web(&alice).await;
    let answer = convergence(&alice).await;
    assert_eq!(entry(&answer, &bob.url()).get("behindSince"), None);
    let held = entry(&answer, &bob.url())["version"].as_u64().unwrap();
    let advance = |bob: &Running, by: Duration| {
        alice.clock.advance(by);
        bob.clock.advance(by);
    };
    let sign = |label: &str| {
        agency_core::teams::set_label(&alice.node, &id("acme"), &id("app"), label.into()).unwrap()
    };

    // Two versions are signed while bob's node is down, half an hour apart.
    bob.stop().await;
    advance(&bob, Duration::minutes(5));
    let missed = agency_proto::clock::format(alice.node.now());
    sign("App 2");
    advance(&bob, Duration::minutes(30));
    let newest = agency_proto::clock::format(alice.node.now());
    sign("App 3");
    bob.start().await;

    let answer = convergence(&alice).await;
    let bob_entry = entry(&answer, &bob.url());
    assert_eq!(bob_entry["version"], held, "{answer}");
    assert_eq!(answer["newest"]["since"], newest);
    assert_eq!(bob_entry["behindSince"], missed, "{answer}");
    assert_eq!(answer["nodes"][0].get("behindSince"), None, "{answer}");

    // The kept answer says the same time, and none once bob's node holds the newest.
    assert_eq!(convergence(&alice).await, answer);
    advance(&bob, Duration::minutes(10));
    deliver_due(&alice.node).await.unwrap();
    let answer = convergence(&alice).await;
    let bob_entry = entry(&answer, &bob.url());
    assert_eq!(bob_entry["version"], held + 2, "{answer}");
    assert_eq!(bob_entry.get("behindSince"), None, "{answer}");
}

#[tokio::test]
async fn a_node_behind_is_late_past_ten_minutes_though_versions_go_on_being_signed_sooner_than_that(
) {
    let (alice, _memory) = alice().await;
    let mut bob = bob_running_web(&alice).await;
    let advance = |bob: &Running, by: Duration| {
        alice.clock.advance(by);
        bob.clock.advance(by);
    };
    let sign = |label: &str| {
        agency_core::teams::set_label(&alice.node, &id("acme"), &id("app"), label.into()).unwrap()
    };

    // Three versions are signed while bob's node is down, five minutes apart.
    bob.stop().await;
    let missed = agency_proto::clock::format(alice.node.now());
    sign("App 2");
    advance(&bob, Duration::minutes(5));
    sign("App 3");
    advance(&bob, Duration::minutes(5));
    let newest = agency_proto::clock::format(alice.node.now());
    sign("App 4");
    bob.start().await;

    let answer = convergence(&alice).await;
    let bob_entry = entry(&answer, &bob.url());
    assert_eq!(bob_entry["behindSince"], missed, "{answer}");
    assert_eq!(
        bob_entry["isLate"], false,
        "ten minutes is not more than ten"
    );
    advance(&bob, Duration::seconds(1));
    let answer = convergence(&alice).await;
    assert_eq!(answer["newest"]["since"], newest);
    assert_eq!(entry(&answer, &bob.url())["isLate"], true, "{answer}");
    assert_eq!(answer["nodes"][0]["isLate"], false);
}

#[tokio::test]
async fn a_node_that_does_not_answer_or_was_not_read_says_why_and_is_not_late() {
    let (alice, _memory) = alice().await;
    let mut bob = bob_running_web(&alice).await;
    bob.stop().await;
    let answer = convergence(&alice).await;
    let bob_entry = entry(&answer, &bob.url());
    assert_eq!(bob_entry["state"], "unreachable");
    assert_eq!(bob_entry["reason"], NO_ANSWER);
    assert_eq!(bob_entry["code"], "couldNotReach");

    // A node whose `about` this node has not read is not asked.
    let carol = node("carol", memory_runtime().0).await;
    orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id("ops"), "ops", carol.url()),
    )
    .unwrap();
    let answer = convergence(&alice).await;
    let carol_entry = entry(&answer, &carol.url());
    assert_eq!(carol_entry["state"], "unreachable");
    assert_eq!(carol_entry["reason"], NOT_KNOWN);
    assert_eq!(carol_entry["code"], "notAsked");
}

#[tokio::test]
async fn a_stranger_learns_nothing_of_the_version_a_node_holds() {
    let (alice, _memory) = alice().await;
    let response = reqwest::Client::new()
        .get(format!("{}/fed/v1/orgs/acme/convergence", alice.url()))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

/// A node that answers every request with 404, counting each in `reads`.
async fn counting_node(reads: Arc<AtomicUsize>) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let app = axum::Router::new().fallback(move || {
        let reads = reads.clone();
        async move {
            reads.fetch_add(1, Ordering::SeqCst);
            axum::http::StatusCode::NOT_FOUND
        }
    });
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    origin
}

#[tokio::test]
async fn a_refresh_reads_at_most_the_cap_of_nodes_and_the_one_past_it_is_not_asked() {
    let (alice, _memory) = alice().await;
    let reads = Arc::new(AtomicUsize::new(0));
    let mut kept = alice.node.store().peer_abouts(&id("acme")).unwrap();
    for at in 0..=MAX_READS {
        let origin = counting_node(reads.clone()).await;
        let team = format!("t{at}");
        orgs::add_team(
            &alice.node,
            &id("acme"),
            TeamPlace::new(id(&team), &team, origin.clone()),
        )
        .unwrap();
        let now = alice.node.now_text();
        let about = PeerAbout {
            about: Some(of_node(&origin)),
            read_at: Some(now.clone()),
            tried_at: now,
            ..PeerAbout::default()
        };
        kept.insert(origin, about);
    }
    alice
        .node
        .store()
        .save_peer_abouts(&id("acme"), &kept)
        .unwrap();

    let answer = convergence(&alice).await;
    assert_eq!(reads.load(Ordering::SeqCst), MAX_READS, "{answer}");
    let capped = answer["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|one| one["reason"] == CAP_REACHED)
        .count();
    assert_eq!(capped, 1, "{answer}");
}

#[tokio::test]
async fn an_answer_is_given_again_until_it_is_kept_for_its_time_and_then_read_anew() {
    let (alice, _memory) = alice().await;
    let reads = Arc::new(AtomicUsize::new(0));
    let origin = counting_node(reads.clone()).await;
    orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id("t"), "t", origin.clone()),
    )
    .unwrap();
    let now = alice.node.now_text();
    let mut kept = alice.node.store().peer_abouts(&id("acme")).unwrap();
    kept.insert(
        origin.clone(),
        PeerAbout {
            about: Some(of_node(&origin)),
            read_at: Some(now.clone()),
            tried_at: now,
            ..PeerAbout::default()
        },
    );
    alice
        .node
        .store()
        .save_peer_abouts(&id("acme"), &kept)
        .unwrap();

    convergence(&alice).await;
    assert_eq!(
        reads.load(Ordering::SeqCst),
        1,
        "the first answer reads the node"
    );
    alice.clock.advance(KEPT_FOR - Duration::seconds(1));
    convergence(&alice).await;
    assert_eq!(
        reads.load(Ordering::SeqCst),
        1,
        "a second before its time is up, the kept answer is given again"
    );
    alice.clock.advance(Duration::seconds(1));
    convergence(&alice).await;
    assert_eq!(
        reads.load(Ordering::SeqCst),
        2,
        "once it has been kept for its time, the node is read again"
    );
}
