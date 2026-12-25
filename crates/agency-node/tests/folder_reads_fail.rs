//! A read of a folder the node decides from covers every file in it or fails (agency#2905): the held root changes, the
//! joins that wait, the outbox and its refused parcels, and the guests. A file that does not parse is an error to each
//! kind of caller, never a shorter list; a folder that is not there holds nothing.
mod common;

use common::{alice, body, get, Running};
use reqwest::StatusCode;

/// A second node under another name, for a test that needs several (`alice` is also the node's variable name).
async fn alice_node() -> Running {
    alice().await.0
}

const FOLDERS: [&str; 5] = [
    "pending-root",
    "waiting-joins",
    "outbox",
    "refused",
    "guests",
];

/// A file that does not parse, put in `folder` of the data directory.
fn break_folder(running: &Running, folder: &str) {
    let path = running.data_dir().join(folder);
    std::fs::create_dir_all(&path).unwrap();
    std::fs::write(path.join("broken.json"), "{ not a record").unwrap();
}

fn says_it_could_not_be_read(words: &str, folder: &str) {
    assert!(words.contains("could not be read"), "{folder}: {words}");
    assert!(words.contains(folder), "{folder} is named: {words}");
    assert!(
        !words.contains("not a record"),
        "{folder}: what a file holds is not in it: {words}"
    );
}

#[tokio::test]
async fn each_read_of_a_folder_fails_naming_it_when_a_file_does_not_parse_and_is_empty_when_there_is_none(
) {
    let (alice, _) = alice().await;
    let store = alice.node.store();
    for folder in FOLDERS {
        let _ = std::fs::remove_dir_all(alice.data_dir().join(folder));
    }
    assert!(store.pending_roots().unwrap().is_empty());
    assert!(store.waiting_joins().unwrap().is_empty());
    assert!(store.pending_parcels().unwrap().is_empty());
    assert!(store.refused_parcels().unwrap().is_empty());
    assert!(store.guests().unwrap().is_empty());
    for folder in FOLDERS {
        break_folder(&alice, folder);
    }
    let errors = [
        ("pending-root", store.pending_roots().unwrap_err()),
        ("waiting-joins", store.waiting_joins().unwrap_err()),
        ("outbox", store.pending_parcels().unwrap_err()),
        ("refused", store.refused_parcels().unwrap_err()),
        ("guests", store.guests().unwrap_err()),
    ];
    for (folder, error) in errors {
        says_it_could_not_be_read(&error.message, folder);
    }
}

#[tokio::test]
async fn a_timed_pass_and_a_use_case_fail_and_do_not_go_on_with_a_shorter_list() {
    let (alice, _) = alice().await;
    break_folder(&alice, "outbox");
    let error = agency_core::outbox::deliver_due(&alice.node)
        .await
        .unwrap_err();
    says_it_could_not_be_read(&error.message, "outbox");
    let error = agency_core::client::decision_log(&alice.node, None).unwrap_err();
    says_it_could_not_be_read(&error.message, "outbox");
    let error = agency_core::push::notify_waiting(&alice.node)
        .await
        .unwrap_err();
    says_it_could_not_be_read(&error.message, "outbox");

    let held = alice_node().await;
    break_folder(&held, "pending-root");
    let error = agency_core::pending_root::waiting(&held.node).unwrap_err();
    says_it_could_not_be_read(&error.message, "pending-root");

    let waiting = alice_node().await;
    break_folder(&waiting, "waiting-joins");
    let error = agency_core::invites::finish_joins(&waiting.node)
        .await
        .unwrap_err();
    says_it_could_not_be_read(&error.message, "waiting-joins");
}

#[tokio::test]
async fn a_route_fails_and_does_not_answer_a_shorter_list() {
    for (folder, path) in [
        ("refused", "/api/decisions"),
        ("outbox", "/api/decisions"),
        ("guests", "/api/orgs/acme/members"),
    ] {
        let (alice, _) = alice().await;
        let (status, answer) = body(get(&alice, path).send().await.unwrap()).await;
        assert_eq!(status, StatusCode::OK, "{path}: {answer}");
        break_folder(&alice, folder);
        let (status, answer) = body(get(&alice, path).send().await.unwrap()).await;
        assert!(
            status.is_server_error(),
            "{folder} {path}: {status} {answer}"
        );
        says_it_could_not_be_read(answer["error"].as_str().unwrap_or_default(), folder);
    }
}

#[tokio::test]
async fn status_says_the_outbox_could_not_be_read_and_still_runs() {
    let (alice, _) = alice().await;
    break_folder(&alice, "outbox");
    let output = common::agency_in(&alice.data_dir())
        .arg("status")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let status = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(status.contains("The outbox could not be read"), "{status}");
}

#[tokio::test]
async fn a_decision_is_not_answered_as_not_found_when_a_folder_it_reads_cannot_be_read() {
    for folder in ["outbox", "refused"] {
        let alice = alice_node().await;
        break_folder(&alice, folder);
        let error = agency_core::client::decision_entry(&alice.node, "any").unwrap_err();
        says_it_could_not_be_read(&error.message, folder);
    }
}

#[tokio::test]
async fn a_held_change_is_not_numbered_taken_back_or_answered_from_a_shorter_list() {
    let alice = alice_node().await;
    let bob = common::joined_bob(&alice).await;
    alice.root_keys.ask_presence(true);
    break_folder(&alice, "pending-root");
    let error = agency_core::pending_root::refuse(&alice.node, "none").unwrap_err();
    says_it_could_not_be_read(&error.message, "pending-root");
    let acme = common::id("acme");
    let error = agency_core::pending_root::join_answer(&alice.node, &acme, "none").unwrap_err();
    says_it_could_not_be_read(&error.message, "pending-root");
    // A change the root's node would hold is not held under a number made from a list that left one out.
    let key = agency_proto::AccountKey::generate().public();
    let added = agency_core::devices::add_device(&bob.node, "Laptop", &key, None)
        .await
        .unwrap();
    assert!(
        matches!(&added[..], [(_, agency_core::devices::Added::Done(result))]
            if result.outcome == agency_proto::client::DeviceChangeOutcome::Queued
                && result.message.as_deref().is_some_and(|words| words.contains("could not be read"))),
        "the root's node did not hold it, and said why: {added:?}"
    );
    std::fs::remove_file(alice.data_dir().join("pending-root/broken.json")).unwrap();
    assert!(
        alice.node.store().pending_roots().unwrap().is_empty(),
        "nothing was held"
    );
}
