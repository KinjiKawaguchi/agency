//! What a node kept of the org's other nodes (`about/<org>.json`) and the app releases it has seen
//! (`clients-seen.json`) are read whole or the read fails (agency#2905). A file that is there and cannot be read is
//! never taken for none: it is never written over, a read of another node is not signed without naming that node,
//! and a feature is not taken for supported or lacking.
mod common;

use agency_core::clients_seen::seen;
use agency_core::orgs;
use agency_core::peer_about::{note_not_found, read_origin, refresh};
use agency_core::read_auth::sign_for_peer;
use agency_core::{routes, ErrorKind};
use agency_proto::org::TeamPlace;
use common::{alice, get, id, Running};
use reqwest::StatusCode;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const BROKEN: &str = "{ not an about";

/// A node that answers every request with 404, and counts the requests.
async fn node_without_the_routes() -> (String, Arc<AtomicUsize>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let hits = Arc::new(AtomicUsize::new(0));
    let counted = hits.clone();
    let app = axum::Router::new().fallback(move || {
        let counted = counted.clone();
        async move {
            counted.fetch_add(1, Ordering::SeqCst);
            StatusCode::NOT_FOUND
        }
    });
    tokio::spawn(async move { axum::serve(listener, app).await });
    (url, hits)
}

fn abouts(alice: &Running) -> PathBuf {
    alice.data_dir().join("about").join("acme.json")
}

/// alice's node with a team `ext` on another node, and what it kept of the org's other nodes broken.
async fn alice_with_abouts_broken() -> (Running, String, Arc<AtomicUsize>) {
    let (alice, _) = alice().await;
    let (url, hits) = node_without_the_routes().await;
    orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id("ext"), "ext", url.clone()),
    )
    .unwrap();
    std::fs::create_dir_all(abouts(&alice).parent().unwrap()).unwrap();
    std::fs::write(abouts(&alice), BROKEN).unwrap();
    (alice, url, hits)
}

fn names_the_file(message: &str, name: &str) {
    assert!(message.contains(name), "names {name}: {message}");
    assert!(message.contains("could not be read"), "{message}");
    assert!(
        !message.contains("not an about") && !message.contains("127.0.0.1"),
        "nothing it holds: {message}"
    );
}

fn is_kept(alice: &Running) -> bool {
    std::fs::read_to_string(abouts(alice)).unwrap() == BROKEN
}

#[tokio::test]
async fn a_read_of_another_node_is_not_signed_while_what_was_kept_of_it_cannot_be_read() {
    let (alice, url, _) = alice_with_abouts_broken().await;
    let path = routes::view(&id("acme"), &id("ext"));
    let error = sign_for_peer(&alice.node, &id("acme"), &url, &path).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Internal);
    names_the_file(&error.message, "about/acme.json");
    // The read of a node's `about` never names it, so it needs nothing kept: it is how the file is made again.
    assert!(sign_for_peer(&alice.node, &id("acme"), &url, &routes::about(&id("acme"))).is_ok());
}

#[tokio::test]
async fn the_reads_of_the_other_nodes_fail_and_write_nothing_over() {
    let (alice, url, _) = alice_with_abouts_broken().await;

    let error = refresh(
        &alice.node,
        &alice
            .node
            .store()
            .load_org(&id("acme"))
            .unwrap()
            .unwrap()
            .body,
    )
    .await
    .unwrap_err();
    names_the_file(&error.message, "about/acme.json");
    assert!(is_kept(&alice), "the pass did not write over it");

    let error = read_origin(&alice.node, &id("acme"), &url)
        .await
        .unwrap_err();
    names_the_file(&error.message, "about/acme.json");
    assert!(is_kept(&alice), "a read of one node did not write over it");

    let error = note_not_found(&alice.node, &id("acme"), &url).unwrap_err();
    names_the_file(&error.message, "about/acme.json");
    assert!(is_kept(&alice), "a 404 noted did not write over it");
}

/// A feature of a team on another node is not read while what was kept of that node cannot be read, and the reason
/// names the file: the node is not taken for one that lists the feature, nor for one that lacks it.
#[tokio::test]
async fn a_feature_of_another_node_is_not_read_and_the_reason_names_the_file() {
    let (alice, _, hits) = alice_with_abouts_broken().await;
    let response = get(&alice, "/api/orgs/acme/effort").send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let answer: serde_json::Value = response.json().await.unwrap();
    let ext = answer["unavailable"]
        .as_array()
        .unwrap()
        .iter()
        .find(|team| team["team"] == "ext")
        .unwrap_or_else(|| panic!("ext is unavailable: {answer}"));
    names_the_file(ext["reason"].as_str().unwrap(), "about/acme.json");
    assert_eq!(hits.load(Ordering::SeqCst), 0, "the node was not called");
    assert!(is_kept(&alice));
}

fn clients_seen(alice: &Running) -> PathBuf {
    alice.data_dir().join("clients-seen.json")
}

/// An app's request is answered while what the node has seen of the apps cannot be read: noting it is not what the
/// request is for. The file is not written over, and what was seen is an error, not none.
#[tokio::test]
async fn the_apps_seen_are_not_written_over_while_they_cannot_be_read() {
    let (alice, _) = alice().await;
    std::fs::write(clients_seen(&alice), BROKEN).unwrap();
    let status = get(&alice, "/api/me")
        .header("x-agency-client", "ios/9.9.9 (1)")
        .send()
        .await
        .unwrap()
        .status();
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        std::fs::read_to_string(clients_seen(&alice)).unwrap(),
        BROKEN,
        "not written over"
    );
    let error = seen(&alice.node).unwrap_err();
    names_the_file(&error.message, "clients-seen.json");
}

/// `agency status` says which of the two cannot be read, instead of listing no peer and no app.
#[tokio::test]
async fn status_says_what_cannot_be_read() {
    let (alice, _, _) = alice_with_abouts_broken().await;
    std::fs::write(clients_seen(&alice), BROKEN).unwrap();
    let output = common::agency_in(&alice.data_dir())
        .arg("status")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(
        said.contains("Peers: about/acme.json of this node could not be read"),
        "{said}"
    );
    assert!(
        said.contains("Apps seen: clients-seen.json of this node could not be read"),
        "{said}"
    );
}

/// `agency status` says that what the team runtimes said cannot be read, instead of "not read yet" for every team.
#[tokio::test]
async fn status_says_the_runtime_releases_cannot_be_read() {
    let (alice, _) = alice().await;
    std::fs::write(alice.data_dir().join("runtime-releases.json"), BROKEN).unwrap();
    let output = common::agency_in(&alice.data_dir())
        .arg("status")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(
        said.contains(
            "runtime release not known: runtime-releases.json of this node could not be read"
        ),
        "{said}"
    );
}
