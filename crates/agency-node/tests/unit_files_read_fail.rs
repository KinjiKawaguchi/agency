//! The files a root's node keeps about a unit's key, and the note of when it took a recovery's start, are read whole or
//! the read fails (agency#2905): a file that is there and cannot be read is never taken for one that is not there, and a
//! change that reads one before it writes does not write over it.
mod common;

use agency_core::ports::{SuspendedKey, UnitMark};
use agency_core::unit_delegations::{suspend, suspend_delegations_of_key};
use common::agent_unit::{acme, delegated};
use common::Running;

const SUSPENDED: &str = "suspended-unit-keys.json";
const MARKS: &str = "orgs/acme.unit-marks.json";
const RECOVERY_NOTE: &str = "orgs/acme.history/000007.recovery-start.json";

fn break_file(running: &Running, file: &str) {
    let path = running.data_dir().join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "{ not a record").unwrap();
}

fn says_it_could_not_be_read(words: &str, file: &str) {
    let name = file.rsplit('/').next().unwrap();
    assert!(words.contains("could not be read"), "{file}: {words}");
    assert!(words.contains(name), "{file} is named: {words}");
    assert!(
        !words.contains("not a record"),
        "{file}: what it holds is not in it: {words}"
    );
}

fn kept(running: &Running, file: &str) -> String {
    std::fs::read_to_string(running.data_dir().join(file)).unwrap()
}

#[tokio::test]
async fn each_file_is_none_when_it_is_not_there_and_an_error_naming_it_when_it_cannot_be_read() {
    let alice = delegated(5).await;
    let store = alice.node.store();
    let _ = std::fs::remove_file(alice.data_dir().join(SUSPENDED));
    assert!(store.suspended_unit_keys(&acme()).unwrap().is_empty());
    assert!(store.unit_marks(&acme()).unwrap().is_empty());
    assert_eq!(store.recovery_started(&acme(), 7).unwrap(), None);
    for file in [SUSPENDED, MARKS, RECOVERY_NOTE] {
        break_file(&alice, file);
    }
    says_it_could_not_be_read(
        &store.suspended_unit_keys(&acme()).unwrap_err().message,
        SUSPENDED,
    );
    says_it_could_not_be_read(&store.unit_marks(&acme()).unwrap_err().message, MARKS);
    says_it_could_not_be_read(
        &store.recovery_started(&acme(), 7).unwrap_err().message,
        RECOVERY_NOTE,
    );
}

#[tokio::test]
async fn a_change_that_reads_a_file_before_it_writes_does_not_write_over_one_it_cannot_read() {
    let alice = delegated(5).await;
    let store = alice.node.store();
    break_file(&alice, SUSPENDED);
    let before = kept(&alice, SUSPENDED);
    let key = common::agent_unit::agent_key().public();
    let error = store
        .set_unit_key_suspended(&acme(), &SuspendedKey::new(common::id("dev"), key), true)
        .unwrap_err();
    says_it_could_not_be_read(&error.message, SUSPENDED);
    assert_eq!(kept(&alice, SUSPENDED), before, "left as it was");

    break_file(&alice, MARKS);
    let before = kept(&alice, MARKS);
    let mark = UnitMark::new(2, common::id("dev"), alice.node.now_text());
    let error = store
        .add_unit_mark(&acme(), &mark, "2000-01-01T00:00:00Z")
        .unwrap_err();
    says_it_could_not_be_read(&error.message, MARKS);
    assert_eq!(kept(&alice, MARKS), before, "left as it was");
}

#[tokio::test]
async fn a_use_case_that_reads_the_suspended_keys_fails_and_does_not_go_on() {
    let alice = delegated(5).await;
    break_file(&alice, SUSPENDED);
    let error = suspend(&alice.node, &acme(), &common::id("dev"), true).unwrap_err();
    says_it_could_not_be_read(&error.message, SUSPENDED);
    let key = common::agent_unit::agent_key().public();
    let error = suspend_delegations_of_key(&alice.node, &key).unwrap_err();
    says_it_could_not_be_read(&error.message, SUSPENDED);
}

#[tokio::test]
async fn status_names_the_files_about_unit_keys_that_cannot_be_read() {
    let alice = delegated(5).await;
    assert!(agency_node::store_files::unreadable_lines(&alice.node).is_empty());
    break_file(&alice, SUSPENDED);
    break_file(&alice, MARKS);

    let lines = agency_node::store_files::unreadable_lines(&alice.node);

    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].contains("suspended unit keys") && lines[0].contains(SUSPENDED),
        "{lines:?}"
    );
    assert!(
        lines[1].contains("unit marks of acme") && lines[1].contains("unit-marks.json"),
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .all(|line| line.contains("never writes over it")),
        "{lines:?}"
    );
}
