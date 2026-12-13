//! A snapshot of an earlier release with one thing broken in the org files and the keys the node trusts: the
//! check must fail, and say where. An unbroken snapshot passes it.
use super::{damaged, rewrite};
use serde_json::Value;
use std::path::Path;

#[test]
fn an_unchanged_snapshot_passes_the_check_the_damaged_ones_fail() {
    assert_eq!(damaged("alice", |_| {}), Ok(1));
    assert!(damaged("bob", |_| {}).is_ok());
}

#[test]
fn a_changed_signature_fails() {
    let error = damaged("alice", |data| {
        rewrite(&data.join("orgs/acme.history/000002.json"), |doc| {
            let signature = doc["signature"].as_str().unwrap().to_owned();
            let first = if signature.starts_with('A') { 'B' } else { 'A' };
            doc["signature"] = Value::String(format!("{first}{}", &signature[1..]));
        });
    })
    .unwrap_err();
    assert!(
        error.contains("version 2") || error.contains("version 1"),
        "{error}"
    );
}

#[test]
fn a_changed_signature_of_the_first_version_fails() {
    let error = damaged("alice", |data| {
        rewrite(&data.join("orgs/acme.history/000001.json"), |doc| {
            doc["signature"] =
                Value::String(doc["signature"].as_str().unwrap().chars().rev().collect());
        });
    })
    .unwrap_err();
    assert!(
        error.contains("acme version 1: the signature of version 1"),
        "{error}"
    );
}

#[test]
fn a_changed_signature_of_the_version_a_member_joined_at_fails() {
    let error = damaged("bob", |data| {
        rewrite(&data.join("orgs/acme.history/000004.json"), |doc| {
            doc["signature"] =
                Value::String(doc["signature"].as_str().unwrap().chars().rev().collect());
        });
    })
    .unwrap_err();
    assert!(error.contains("does not match its root key"), "{error}");
}

#[test]
fn a_changed_body_fails() {
    let error = damaged("alice", |data| {
        rewrite(&data.join("orgs/acme.history/000003.json"), |doc| {
            doc["body"]["label"] = Value::String("Changed".into());
        });
    })
    .unwrap_err();
    assert!(
        error.contains("version 3") || error.contains("last version"),
        "{error}"
    );
}

#[test]
fn a_gap_in_the_versions_fails() {
    let error = damaged("alice", |data| {
        std::fs::remove_file(data.join("orgs/acme.history/000003.json")).unwrap();
    })
    .unwrap_err();
    assert!(error.contains("version 4"), "{error}");
}

#[test]
fn a_current_definition_that_is_not_the_last_version_fails() {
    let error = damaged("alice", |data| {
        std::fs::copy(
            data.join("orgs/acme.history/000004.json"),
            data.join("orgs/acme.json"),
        )
        .unwrap();
    })
    .unwrap_err();
    assert!(error.contains("not the last version"), "{error}");
}

#[test]
fn a_root_key_the_node_does_not_trust_fails() {
    let error = damaged("bob", |data| {
        rewrite(&data.join("config.json"), |config| {
            config["trusted"][0]["rootFingerprint"] = Value::String("0".repeat(32));
        });
    })
    .unwrap_err();
    assert!(
        error.contains("the root key the node trusts for acme"),
        "{error}"
    );
}

#[test]
fn an_org_with_no_trusted_root_key_fails() {
    let error = damaged("bob", |data| {
        rewrite(&data.join("config.json"), |config| {
            config["trusted"] = Value::Array(Vec::new());
        });
    })
    .unwrap_err();
    assert!(error.contains("trusts no root key of acme"), "{error}");
}

#[test]
fn the_note_of_a_recovery_start_is_read_and_is_not_a_version() {
    let note = |data: &Path, text: &str| {
        std::fs::write(
            data.join("orgs/acme.history/000003.recovery-start.json"),
            text,
        )
        .unwrap();
    };
    assert_eq!(
        damaged("alice", |data| note(data, "\"2026-11-24T12:00:00Z\"")),
        Ok(1)
    );
    let error = damaged("alice", |data| note(data, "{}")).unwrap_err();
    assert!(
        error.contains("recovery start of acme version 3 does not read"),
        "{error}"
    );
}

#[test]
fn the_note_of_when_a_version_was_taken_is_read_and_is_not_a_version() {
    let note = |data: &Path, text: &str| {
        std::fs::write(data.join("orgs/acme.history/000003.taken.json"), text).unwrap();
    };
    assert_eq!(
        damaged("alice", |data| note(data, "\"2026-11-24T12:00:00Z\"")),
        Ok(1)
    );
    let error = damaged("alice", |data| note(data, "{}")).unwrap_err();
    assert!(
        error.contains("when acme version 3 was taken does not read"),
        "{error}"
    );
}
