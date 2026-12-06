//! The two files of a data directory that hold what the node keeps of how it was used, written by releases from
//! v0.8.0 on: `conversation-reads.json` (what the account has read of its conversations with agents) and
//! `deprecated-handoffs.json` (how many times the deprecated state-only form of the app handoff was used). What the
//! node reads of each is compared with what is on disk, field by field. A file the snapshots do not hold is written by
//! hand as the release's types write it.
use super::{damaged, parse_file};
use agency_adapters::files::DataDir;
use agency_core::ports::{ConversationStore, DeprecatedHandoffStore};
use serde_json::{json, Value};
use std::path::Path;

/// Reads each of these files through the node, when the data directory has it.
pub(super) fn check(store: &DataDir, data: &Path) -> Result<(), String> {
    check_conversation_reads(store, data)?;
    check_deprecated_handoffs(store, data)
}

/// `conversation-reads.json`: the marks the node reads are those on disk, with when it began keeping them. (A file the
/// node cannot read at all is begun again when it opens, so only a file it reads differently is left to find.)
fn check_conversation_reads(store: &dyn ConversationStore, data: &Path) -> Result<(), String> {
    let path = data.join("conversation-reads.json");
    if !path.exists() {
        return Ok(());
    }
    let written = parse_file(&path)?;
    let read = store.conversation_reads().map(|reads| json!(reads));
    if read.as_ref() != Some(&written) {
        return Err(format!(
            "conversation-reads.json holds {written} and the node reads {read:?}"
        ));
    }
    Ok(())
}

/// `deprecated-handoffs.json`: the count the node reads and the time it began to count are those on disk.
fn check_deprecated_handoffs(store: &dyn DeprecatedHandoffStore, data: &Path) -> Result<(), String> {
    let path = data.join("deprecated-handoffs.json");
    if !path.exists() {
        return Ok(());
    }
    let written = parse_file(&path)?;
    let read = store.deprecated_handoffs().map(|counted| json!(counted));
    if read.as_ref() != Some(&written) {
        return Err(format!(
            "deprecated-handoffs.json holds {written} and the node reads {read:?}"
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

#[test]
fn the_count_of_the_deprecated_handoff_is_read() {
    let counted = json!({ "since": "2026-12-06T06:01:10Z", "count": 4 });
    assert_eq!(kept_by_hand("deprecated-handoffs.json", &counted), Ok(1));
}

#[test]
fn a_count_the_node_cannot_read_fails() {
    let bad = json!({ "since": "2026-12-06T06:01:10Z", "count": "four" });
    let error = kept_by_hand("deprecated-handoffs.json", &bad).unwrap_err();
    assert!(error.contains("deprecated-handoffs.json holds"), "{error}");
}
