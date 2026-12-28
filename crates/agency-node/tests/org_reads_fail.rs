//! A read of the org store covers every org or fails (agency#2905): an org file that does not parse, and an orgs folder that
//! cannot be read, are an error to each kind of caller (a timed pass, a route, a command, `agency status`), never a
//! shorter list. A node with no orgs folder at all has no orgs.
mod common;

use agency_core::push::notify_waiting;
use common::{alice, body, get, Running};
use reqwest::StatusCode;

/// The two ways the orgs cannot all be read: a file that does not parse, and a file where the folder was.
fn break_the_orgs(running: &Running, how: usize) {
    let orgs = running.data_dir().join("orgs");
    if how == 0 {
        std::fs::write(orgs.join("acme.json"), "{ not an org").unwrap();
    } else {
        std::fs::remove_dir_all(&orgs).unwrap();
        std::fs::write(&orgs, "").unwrap();
    }
}

const WAYS: [&str; 2] = [
    "an org file that does not parse",
    "an orgs folder that is not one",
];

fn says_orgs_could_not_be_read(words: &str, way: &str) {
    assert!(words.contains("could not be read"), "{way}: {words}");
    assert!(
        !words.contains("not an org"),
        "{way}: what a file holds is not in it: {words}"
    );
}

#[tokio::test]
async fn a_timed_pass_fails_and_changes_nothing_when_the_orgs_cannot_be_read() {
    for (how, way) in WAYS.iter().enumerate() {
        let (alice, _) = alice().await;
        notify_waiting(&alice.node).await.unwrap();
        let before = alice.node.store().notified();
        break_the_orgs(&alice, how);
        let error = notify_waiting(&alice.node).await.unwrap_err();
        says_orgs_could_not_be_read(&error.message, way);
        assert_eq!(
            alice.node.store().notified(),
            before,
            "{way}: nothing was recorded"
        );
        let error = agency_core::ships::record_all(&alice.node)
            .await
            .unwrap_err();
        says_orgs_could_not_be_read(&error.message, way);
        let error = agency_core::views::waiting_lines(&alice.node).unwrap_err();
        says_orgs_could_not_be_read(&error.message, way);
        let error = agency_core::conversations::replies_for(&alice.node).unwrap_err();
        says_orgs_could_not_be_read(&error.message, way);
    }
}

#[tokio::test]
async fn a_route_fails_and_does_not_answer_a_shorter_list_when_the_orgs_cannot_be_read() {
    for (how, way) in WAYS.iter().enumerate() {
        let (alice, _) = alice().await;
        let (status, answer) = body(get(&alice, "/api/me").send().await.unwrap()).await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        break_the_orgs(&alice, how);
        for path in ["/api/me", "/api/funding"] {
            let (status, answer) = body(get(&alice, path).send().await.unwrap()).await;
            assert!(status.is_server_error(), "{way} {path}: {status} {answer}");
            says_orgs_could_not_be_read(answer["error"].as_str().unwrap_or_default(), way);
            assert!(answer.get("orgs").is_none(), "{way} {path}: {answer}");
        }
    }
}

#[tokio::test]
async fn a_command_fails_when_the_orgs_cannot_be_read() {
    for (how, way) in WAYS.iter().enumerate() {
        let (alice, _) = alice().await;
        break_the_orgs(&alice, how);
        let key = agency_proto::AccountKey::generate().public();
        let error = agency_core::devices::add_device(&alice.node, "Phone", &key, None)
            .await
            .unwrap_err();
        says_orgs_could_not_be_read(&error.message, way);
        let error = agency_core::unit_delegations::suspend_delegations_of_key(&alice.node, &key)
            .unwrap_err();
        says_orgs_could_not_be_read(&error.message, way);
    }
}

#[tokio::test]
async fn status_says_the_orgs_could_not_be_read_and_not_a_node_with_no_orgs() {
    for (how, way) in WAYS.iter().enumerate() {
        let (alice, _) = alice().await;
        let said = |running: &Running| {
            let output = common::agency_in(&running.data_dir())
                .arg("status")
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            String::from_utf8_lossy(&output.stdout).into_owned()
        };
        assert!(
            said(&alice).contains("Org acme"),
            "{way}: the org is listed"
        );
        break_the_orgs(&alice, how);
        let status = said(&alice);
        assert!(
            status.contains("The orgs could not be read"),
            "{way}: {status}"
        );
        assert!(!status.contains("Org acme"), "{way}: {status}");
    }
}

#[tokio::test]
async fn a_node_with_no_orgs_folder_has_no_orgs_and_the_reads_answer_it() {
    let (alice, _) = alice().await;
    std::fs::remove_dir_all(alice.data_dir().join("orgs")).unwrap();
    assert!(alice.node.store().read_orgs().unwrap().is_empty());
    let (status, answer) = body(get(&alice, "/api/me").send().await.unwrap()).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["orgs"].as_array().map(Vec::len), Some(0), "{answer}");
    assert!(agency_core::conversations::replies_for(&alice.node)
        .unwrap()
        .is_empty());
}
