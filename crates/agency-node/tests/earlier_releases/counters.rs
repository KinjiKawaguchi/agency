//! The file of a data directory that holds what the node keeps of how it was used, written by releases from v0.8.0 on:
//! `conversation-reads.json` (what the account has read of its conversations with agents). What the node reads of it is
//! compared with what is on disk, field by field. A file the snapshots do not hold is written by hand as the release's
//! types write it.
use super::{damaged, parse_file};
use agency_adapters::files::DataDir;
use agency_core::ports::ConversationStore;
use serde_json::{json, Value};
use std::path::Path;

/// Reads each of these files through the node, when the data directory has it.
pub(super) fn check(store: &DataDir, data: &Path) -> Result<(), String> {
    check_conversation_reads(store, data)
}

/// `conversation-reads.json`: the marks the node reads are those on disk, with when it began keeping them. A file the
/// node cannot read stops it from opening, so the one left to find here is a file it reads differently.
fn check_conversation_reads(store: &dyn ConversationStore, data: &Path) -> Result<(), String> {
    let path = data.join("conversation-reads.json");
    if !path.exists() {
        return Ok(());
    }
    let written = parse_file(&path)?;
    let read = store
        .conversation_reads()
        .map_err(|error| error.to_string())?
        .map(|reads| json!(reads));
    if read.as_ref() != Some(&written) {
        return Err(format!(
            "conversation-reads.json holds {written} and the node reads {read:?}"
        ));
    }
    Ok(())
}

/// What a node that has had a conversation open keeps: one mark, and when it began keeping them.
fn marked() -> Value {
    json!({
        "since": "2026-12-06T06:01:10Z",
        "marks": { "acme/app/dev": { "id": "e1", "seq": 3 } }
    })
}

fn kept_by_hand(file: &str, text: &Value) -> Result<usize, String> {
    damaged("alice", |data| {
        std::fs::write(data.join(file), text.to_string()).unwrap();
    })
}

#[test]
fn the_read_marks_a_node_kept_are_read() {
    assert_eq!(kept_by_hand("conversation-reads.json", &marked()), Ok(1));
}

#[test]
fn a_read_mark_with_a_field_the_node_does_not_know_is_not_read() {
    let mut extra = marked();
    extra["marks"]["acme/app/dev"]["note"] = json!("kept");
    let error = kept_by_hand("conversation-reads.json", &extra).unwrap_err();
    assert!(error.contains("conversation-reads.json holds"), "{error}");
}
