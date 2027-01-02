//! The owner's view of the nodes' funding (`GET /api/funding`, docs/protocol.md, "Funding read by another node"): the
//! home node's own sources first, then each other node of the account's orgs as it answered, or why it shows nothing;
//! at most `MAX_READS` reads a refresh, the shared orgs' tries counted, and the answer kept for a minute.
mod common;

use agency_core::about::of_node;
use agency_core::config::{FundingConfig, UsageCollector};
use agency_core::federation_config::FundingReader;
use agency_core::funding_overview::{
    CAP_REACHED, MAX_READS, MAX_RELEASE_CHARS, NOT_KNOWN, NO_ANSWER, REFUSED,
};
use agency_core::orgs;
use agency_core::peer_about::{refresh, PeerAbout};
use agency_proto::about::Capability;
use agency_proto::client::FundingKind;
use agency_proto::clock::Duration;
use agency_proto::funding::subscription_hash;
use agency_proto::org::TeamPlace;
use common::{alice, body, get, id, joined_bob, memory_runtime, node, Running};
use reqwest::StatusCode;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const ACCOUNT: &str = "6f1c2d3e-4a5b-4c6d-8e7f-90a1b2c3d4e5";

/// A node that answers every read of a funding: the stranger's 404 in the orgs of `refusing`, and one source in the
/// others. Each read is counted in `reads`.
async fn fake_node(refusing: &'static [&'static str], reads: Arc<AtomicUsize>) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let app = axum::Router::new().fallback(move |uri: axum::http::Uri| {
        let reads = reads.clone();
        async move {
            reads.fetch_add(1, Ordering::SeqCst);
            let org = uri.path().split('/').nth(4).unwrap_or_default().to_owned();
            if refusing.contains(&org.as_str()) {
                return (
                    axum::http::StatusCode::NOT_FOUND,
                    axum::Json(json!({"error": "not found"})),
                );
            }
            let source =
                json!({"id": "max", "label": "Max", "kind": "subscription", "windows": []});
            (
                axum::http::StatusCode::OK,
                axum::Json(json!({ "sources": [source] })),
            )
        }
    });
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    origin
}

/// Places a team of `org` on `origin` and keeps an `about` of it read now, which lists `fundingReads` unless
/// `is_offered` is false.
fn place_on(home: &Running, org: &str, team: &str, origin: &str, is_offered: bool) {
    orgs::add_team(&home.node, &id(org), TeamPlace::new(id(team), team, origin)).unwrap();
    let mut about = of_node(origin);
    if !is_offered {
        about
            .capabilities
            .retain(|name| name != Capability::FundingReads.name());
    }
    let mut kept = home.node.store().peer_abouts(&id(org)).unwrap();
    let now = home.node.now_text();
    kept.insert(
        origin.to_owned(),
        PeerAbout {
            about: Some(about),
            read_at: Some(now.clone()),
            tried_at: now,
            ..PeerAbout::default()
        },
    );
    home.node.store().save_peer_abouts(&id(org), &kept).unwrap();
}

async fn overview(home: &Running) -> Value {
    let (status, answer) = body(get(home, "/api/funding").send().await.unwrap()).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer
}

/// Each other node's state, by origin.
fn states(answer: &Value) -> BTreeMap<String, Value> {
    let nodes = answer["nodes"].as_array().unwrap();
    assert_eq!(nodes[0]["isHome"], true);
    let others = nodes[1..].iter().map(|one| {
        assert_eq!(one["isHome"], false);
        (
            one["node"]["origin"].as_str().unwrap().to_owned(),
            one.clone(),
        )
    });
    others.collect()
}

#[tokio::test]
async fn a_refresh_makes_at_most_the_cap_of_reads_with_each_orgs_try_counted_and_the_nodes_past_it_are_unreachable(
) {
    let home = node("alice", memory_runtime().0).await;
    orgs::create(&home.node, id("acme"), "Acme".into()).unwrap();
    orgs::create(&home.node, id("beta"), "Beta".into()).unwrap();
    let reads = Arc::new(AtomicUsize::new(0));
    // Ten nodes, each shared in two orgs and refusing the first: ten reads, then ten more tries, of which six fit.
    let mut origins = Vec::new();
    for at in 0..10 {
        let origin = fake_node(&["acme"], reads.clone()).await;
        place_on(&home, "acme", &format!("a{at}"), &origin, true);
        place_on(&home, "beta", &format!("b{at}"), &origin, true);
        origins.push(origin);
    }
    let answer = overview(&home).await;
    assert_eq!(reads.load(Ordering::SeqCst), MAX_READS);
    let states = states(&answer);
    assert_eq!(states.len(), 10);
    let read = states.values().filter(|one| one["state"] == "read").count();
    let capped: Vec<&Value> = states
        .values()
        .filter(|one| one["state"] == "unreachable")
        .collect();
    assert_eq!(
        (read, capped.len()),
        (MAX_READS - 10, 10 - (MAX_READS - 10))
    );
    assert!(
        capped
            .iter()
            .all(|one| one["reason"] == CAP_REACHED && one["code"] == "notAsked"),
        "{answer}"
    );
    let order: Vec<&String> = states.keys().collect();
    let mut sorted = order.clone();
    sorted.sort();
    assert_eq!(order, sorted, "the other nodes come by origin");
}

#[tokio::test]
async fn a_node_shows_why_it_has_nothing_and_the_answer_is_kept_for_a_minute_unless_the_config_changes(
) {
    let home = node("alice", memory_runtime().0).await;
    orgs::create(&home.node, id("acme"), "Acme".into()).unwrap();
    let reads = Arc::new(AtomicUsize::new(0));
    let refusing = fake_node(&["acme"], reads.clone()).await;
    let answering = fake_node(&[], reads.clone()).await;
    let lacking = fake_node(&[], reads.clone()).await;
    let unknown = fake_node(&[], reads.clone()).await;
    place_on(&home, "acme", "refusing", &refusing, true);
    place_on(&home, "acme", "answering", &answering, true);
    place_on(&home, "acme", "lacking", &lacking, false);
    // The release is the node's own text: a character that reorders the line, and more than fits.
    let mut kept = home.node.store().peer_abouts(&id("acme")).unwrap();
    let about = kept.get_mut(&lacking).unwrap().about.as_mut().unwrap();
    about.node = format!("0.6.0\u{202e}{}", "9".repeat(60));
    home.node
        .store()
        .save_peer_abouts(&id("acme"), &kept)
        .unwrap();
    orgs::add_team(
        &home.node,
        &id("acme"),
        TeamPlace::new(id("unknown"), "u", &unknown),
    )
    .unwrap();

    let answer = overview(&home).await;
    let shown = states(&answer);
    assert_eq!(shown[&refusing]["state"], "notShown", "{answer}");
    assert_eq!(shown[&answering]["state"], "read");
    assert_eq!(shown[&answering]["sources"][0]["id"], "max");
    assert_eq!(shown[&answering]["sources"][0]["sameAs"], json!([]));
    assert_eq!(shown[&lacking]["state"], "notOffered");
    assert_eq!(
        shown[&lacking]["release"],
        format!("0.6.0?{}", "9".repeat(MAX_RELEASE_CHARS - 6))
    );
    assert_eq!(shown[&unknown]["state"], "unreachable");
    assert_eq!(shown[&unknown]["reason"], NOT_KNOWN);
    assert_eq!(shown[&unknown]["code"], "notAsked");
    let host = answering.strip_prefix("http://").unwrap();
    assert_eq!(shown[&answering]["node"]["label"], host);
    assert_eq!(
        reads.load(Ordering::SeqCst),
        2,
        "only the nodes that offer it are asked"
    );

    home.clock.advance(Duration::seconds(30));
    assert_eq!(overview(&home).await, answer);
    assert_eq!(reads.load(Ordering::SeqCst), 2, "kept for a minute");

    home.node
        .update_config(|config| {
            config
                .home_nodes
                .push(agency_core::config::HomeNodeConfig::new("lab", &answering))
        })
        .unwrap();
    let relabelled = overview(&home).await;
    assert_eq!(
        reads.load(Ordering::SeqCst),
        4,
        "a change of the config drops it"
    );
    assert_eq!(states(&relabelled)[&answering]["node"]["label"], "lab");

    // A minute to the second: the answer is kept for less than a minute.
    home.clock.advance(Duration::seconds(60));
    overview(&home).await;
    assert_eq!(
        reads.load(Ordering::SeqCst),
        6,
        "a minute later the nodes are read again"
    );
}

/// Gives `running` a Claude source `source`, kept by its collector, signed in to `ACCOUNT`; returns the usage file.
fn with_subscription(running: &Running, source: &str) -> tempfile::NamedTempFile {
    let file = tempfile::NamedTempFile::new().unwrap();
    let kept = subscription_hash("claude", ACCOUNT);
    std::fs::write(file.path(), format!(r#"{{"subscription":"{kept}"}}"#)).unwrap();
    let config = FundingConfig {
        id: id(source),
        label: source.to_uppercase(),
        kind: FundingKind::Subscription,
        usage_file: Some(file.path().into()),
        collector: Some(UsageCollector::Claude {
            config_dir: None,
            session_config_dir: None,
            renew: false,
            command: None,
        }),
        seven_day_threshold: None,
    };
    running
        .node
        .update_config(|node_config| node_config.funding.push(config))
        .unwrap();
    file
}

#[tokio::test]
async fn the_home_nodes_own_source_and_a_peers_source_of_one_account_are_the_same_both_ways() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    // Bob's node is a node of acme for alice: a team of acme runs there.
    orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id("web"), "web", bob.url()),
    )
    .unwrap();
    let _alices = with_subscription(&alice, "max");
    let _bobs = with_subscription(&bob, "lab-max");
    let reader = FundingReader::new(
        id("acme"),
        id("alice"),
        alice.node.key().public().fingerprint(),
    );
    bob.node
        .update_config(|config| config.federation.funding_readers.push(reader))
        .unwrap();
    let definition = alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body;
    refresh(&alice.node, &definition).await.unwrap();

    let answer = overview(&alice).await;
    let home = &answer["nodes"][0];
    assert_eq!(home["node"]["origin"], alice.url());
    assert_eq!(home["state"], "read");
    assert_eq!(
        home["sources"][0]["sameAs"],
        json!([{ "origin": bob.url(), "source": "lab-max" }]),
        "{answer}"
    );
    let peer = &states(&answer)[&bob.url()];
    assert_eq!(peer["state"], "read", "{answer}");
    assert_eq!(
        peer["sources"][0]["sameAs"],
        json!([{ "origin": alice.url(), "source": "max" }])
    );
    assert!(
        peer["sources"][0].get("account").is_none(),
        "the value stays on the home node"
    );
}

#[tokio::test]
async fn two_spellings_of_one_node_are_one_node_read_once() {
    let home = node("alice", memory_runtime().0).await;
    orgs::create(&home.node, id("acme"), "Acme".into()).unwrap();
    orgs::create(&home.node, id("beta"), "Beta".into()).unwrap();
    let reads = Arc::new(AtomicUsize::new(0));
    let fake = fake_node(&[], reads.clone()).await;
    let port = fake.rsplit(':').next().unwrap();
    let lower = format!("http://localhost:{port}");
    let upper = format!("http://LOCALHOST:{port}");
    place_on(&home, "acme", "a", &lower, true);
    place_on(&home, "beta", "b", &upper, true);
    let answer = overview(&home).await;
    let shown = states(&answer);
    assert_eq!(shown.keys().collect::<Vec<_>>(), [&lower], "{answer}");
    assert_eq!(shown[&lower]["state"], "read", "{answer}");
    assert_eq!(reads.load(Ordering::SeqCst), 1);
}

/// A node that answers every read with an error: 500, with its own words.
async fn erring_node() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let app = axum::Router::new().fallback(|| async {
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(json!({"error": "the disk is full"})),
        )
    });
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    origin
}

#[tokio::test]
async fn a_node_that_erred_or_did_not_answer_says_why_with_a_code_beside_its_words() {
    let home = node("alice", memory_runtime().0).await;
    orgs::create(&home.node, id("acme"), "Acme".into()).unwrap();
    let erring = erring_node().await;
    let silent = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", listener.local_addr().unwrap())
    };
    place_on(&home, "acme", "erring", &erring, true);
    place_on(&home, "acme", "silent", &silent, true);

    let answer = overview(&home).await;
    let shown = states(&answer);
    assert_eq!(shown[&erring]["state"], "unreachable", "{answer}");
    assert_eq!(shown[&erring]["reason"], REFUSED);
    assert_eq!(shown[&erring]["code"], "refused");
    assert_eq!(shown[&silent]["state"], "unreachable", "{answer}");
    assert_eq!(shown[&silent]["reason"], NO_ANSWER);
    assert_eq!(shown[&silent]["code"], "couldNotReach");
}

/// A node that answers every read with `source`.
async fn node_answering(source: Value) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let app = axum::Router::new().fallback(move || {
        let source = source.clone();
        async move { axum::Json(json!({ "sources": [source] })) }
    });
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    origin
}

/// A window of another node carries the forecast the home node works out by its own clock, and not one that node
/// sent (docs/protocol.md, "Where a window is going").
#[tokio::test]
async fn a_peers_window_carries_the_home_nodes_forecast_and_not_the_one_it_sent() {
    let home = node("alice", memory_runtime().0).await;
    orgs::create(&home.node, id("acme"), "Acme".into()).unwrap();
    // Three of five hours in at 50%: the pace ends at 83%, so the window will go unused.
    let resets_at = agency_proto::clock::format(home.node.now() + Duration::hours(2));
    let sent = json!({
        "id": "max", "label": "Max", "kind": "subscription",
        "windows": [{
            "name": "fiveHour", "lengthHours": 5, "utilization": 50, "resetsAt": resets_at,
            "forecast": { "projectedAtReset": 500, "status": "willRunOut" }
        }]
    });
    let origin = node_answering(sent).await;
    place_on(&home, "acme", "answering", &origin, true);

    let answer = overview(&home).await;
    let window = &states(&answer)[&origin]["sources"][0]["windows"][0];
    assert_eq!(
        window["forecast"],
        json!({ "projectedAtReset": 83, "hasPace": true, "status": "unused" }),
        "{answer}"
    );
    // The answer kept for a minute carries it too.
    let kept = overview(&home).await;
    assert_eq!(
        states(&kept)[&origin]["sources"][0]["windows"][0]["forecast"],
        window["forecast"],
        "{kept}"
    );
}

/// What the home node kept of the org's other nodes cannot be read: a node is not asked, and says why, with the code
/// of a node not asked; it is not taken for one that offers its funding, nor for one that does not.
#[tokio::test]
async fn a_node_is_not_asked_while_what_was_kept_of_it_cannot_be_read() {
    let home = node("alice", memory_runtime().0).await;
    orgs::create(&home.node, id("acme"), "Acme".into()).unwrap();
    let reads = Arc::new(AtomicUsize::new(0));
    let origin = fake_node(&[], reads.clone()).await;
    place_on(&home, "acme", "far", &origin, true);
    std::fs::write(
        home.data_dir().join("about").join("acme.json"),
        "{ not an about",
    )
    .unwrap();

    let answer = overview(&home).await;
    let shown = states(&answer);
    assert_eq!(shown[&origin]["state"], "unreachable", "{answer}");
    assert!(
        shown[&origin]["reason"]
            .as_str()
            .unwrap()
            .contains("about/acme.json"),
        "{answer}"
    );
    assert_eq!(shown[&origin]["code"], "notAsked");
    assert_eq!(reads.load(Ordering::SeqCst), 0, "the node was not read");
}
