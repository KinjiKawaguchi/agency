//! A snapshot of an earlier release with one thing broken in the node's other entries (the decision log, a
//! replica, its configuration, the format marker, a file nothing checks): the check must fail, and say where.
use super::{damaged, rewrite};
use serde_json::Value;
use std::path::Path;

#[test]
fn a_decision_log_the_node_cannot_read_fails() {
    let error = damaged("alice", |data| {
        rewrite(&data.join("decisions.json"), |log| {
            log.as_array_mut().unwrap()[0]["kind"] = Value::String("no-such-kind".into());
        });
    })
    .unwrap_err();
    assert!(
        error.contains("decisions.json holds 1 records and the node reads 0"),
        "{error}"
    );
}

#[test]
fn a_replica_the_node_cannot_read_fails() {
    let error = damaged("bob", |data| {
        rewrite(&data.join("replicas/acme/app.json"), |replica| {
            replica["view"]["requests"] = Value::String("not a list".into());
        });
    })
    .unwrap_err();
    assert!(
        error.contains("replica of acme/app does not read"),
        "{error}"
    );
}

#[test]
fn a_configuration_the_node_cannot_read_fails() {
    let error = damaged("alice", |data| {
        rewrite(&data.join("config.json"), |config| {
            config["listen"] = Value::Bool(true);
        });
    })
    .unwrap_err();
    assert!(error.contains("config.json"), "{error}");
}

#[test]
fn a_file_with_no_check_fails() {
    let error = damaged("alice", |data| {
        std::fs::write(data.join("something-new.json"), "{}").unwrap();
    })
    .unwrap_err();
    assert!(error.contains("something-new.json"), "{error}");
}

#[test]
fn a_data_format_file_with_a_number_today_s_node_reads_passes() {
    let format = |data: &Path| std::fs::write(data.join("format"), "1\n").unwrap();
    assert_eq!(damaged("alice", format), Ok(1));
}

#[test]
fn a_data_format_file_with_a_newer_number_or_none_fails() {
    let newer = damaged("alice", |data| {
        std::fs::write(data.join("format"), "999\n").unwrap()
    })
    .unwrap_err();
    assert!(
        newer.contains("written by a newer release (data format 999"),
        "{newer}"
    );
    let none = damaged("alice", |data| {
        std::fs::write(data.join("format"), "abc\n").unwrap()
    })
    .unwrap_err();
    assert!(
        none.contains("the data format file does not hold a number"),
        "{none}"
    );
}
