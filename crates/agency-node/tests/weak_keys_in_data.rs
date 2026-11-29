//! A weak public key (a point of small order) in what a node kept (agency#1014): a node of an older release took such
//! keys, and a node of this one reads none. The file that holds one is not read and is left as it is, and `agency
//! status` says which files they are, so that it is not silent.
mod common;

use agency_adapters::files::DataDir;
use agency_core::ports::{DeviceRequestStore, OrgStore};
use common::{alice, Running};
use serde_json::Value;

/// The identity point, the key of order 1, as a definition writes it.
const IDENTITY: &str = "AQAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";

fn status_of(running: &Running) -> String {
    let output = common::agency_in(&running.data_dir())
        .arg("status")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// `file` of the data directory with every string equal to `key` replaced by `with`.
fn put_weak_key(running: &Running, file: &str, key: &str, with: &str) -> String {
    let path = running.data_dir().join(file);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains(key), "{file} holds the key");
    let written = text.replace(key, with);
    std::fs::write(&path, &written).unwrap();
    written
}

#[tokio::test]
async fn an_org_file_with_a_weak_key_is_not_read_is_left_as_it_is_and_status_names_it() {
    let (alice, _) = alice().await;
    assert!(
        !status_of(&alice).contains("weak public key"),
        "a node with no weak key says nothing"
    );
    alice.warn_of_weak_keys();
    let log =
        || std::fs::read_to_string(alice.data_dir().join("logs/node.jsonl")).unwrap_or_default();
    assert!(!log().contains("weak public key"), "nothing to say yet");
    let key = alice.node.key().public().encoded();
    let written = put_weak_key(&alice, "orgs/acme.json", &key, IDENTITY);

    let data = DataDir::new(alice.data_dir());
    assert!(data.load_org(&common::id("acme")).is_none(), "not read");
    assert!(data.orgs().is_empty());
    let status = status_of(&alice);
    assert!(
        status.contains("orgs/acme.json holds a weak public key"),
        "{status}"
    );
    assert_eq!(
        std::fs::read_to_string(alice.data_dir().join("orgs/acme.json")).unwrap(),
        written,
        "left as it is"
    );
    alice.warn_of_weak_keys();
    assert!(
        log().contains("orgs/acme.json holds a weak public key"),
        "the start of serve says it in the log: {}",
        log()
    );
}

#[tokio::test]
async fn a_request_file_with_a_weak_key_is_not_read_and_status_names_it() {
    let (alice, _) = alice().await;
    let request = serde_json::json!([{
        "label": "Phone",
        "publicKey": IDENTITY,
        "requestedAt": "2026-11-24T12:00:00Z",
    }]);
    std::fs::write(
        alice.data_dir().join("device-requests.json"),
        serde_json::to_string(&request).unwrap(),
    )
    .unwrap();
    assert!(DataDir::new(alice.data_dir()).device_requests().is_empty());
    let status = status_of(&alice);
    assert!(
        status.contains("device-requests.json holds a weak public key"),
        "{status}"
    );
}

#[tokio::test]
async fn files_that_hold_no_key_of_small_order_and_the_logs_are_not_named() {
    let (alice, _) = alice().await;
    // 32 bytes that are no weak point, and text that only looks like a key.
    let honest = alice.node.key().public().encoded();
    let notes: Value = serde_json::json!({ "key": honest, "text": "AQAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAB=" });
    std::fs::write(
        alice.data_dir().join("notes.json"),
        serde_json::to_string(&notes).unwrap(),
    )
    .unwrap();
    // What the node writes for others to read is not a store of keys.
    std::fs::create_dir_all(alice.data_dir().join("logs")).unwrap();
    std::fs::write(
        alice.data_dir().join("logs/said.json"),
        format!("{{\"said\": \"{IDENTITY}\"}}"),
    )
    .unwrap();
    assert!(!status_of(&alice).contains("weak public key"));
}
