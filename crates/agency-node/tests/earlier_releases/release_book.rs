//! `releases.json`, the release book ("Release arrival" of docs/protocol.md): the node reads what is on disk, field for
//! field. A release before v0.27.0 wrote none, so a book as v0.27.0 writes it is also written by hand, and is read
//! whichever snapshots are kept.
use super::{damaged, parse_file};
use agency_adapters::files::DataDir;
use agency_core::ports::ReleaseStore;
use std::path::Path;

/// Reads the release book through the node, when the data directory has one.
pub(super) fn check(store: &dyn ReleaseStore, data: &Path) -> Result<(), String> {
    let path = data.join("releases.json");
    if !path.exists() {
        return Ok(());
    }
    let written = parse_file(&path)?;
    let read = store
        .release_book()
        .map_err(|error| format!("releases.json does not read: {}", error.message))?;
    let read = serde_json::to_value(read).unwrap();
    if read != written {
        return Err(format!(
            "releases.json holds {written} and the node reads {read}"
        ));
    }
    Ok(())
}

/// A release book as v0.27.0's types write it (`ReleaseBook` and `NodeRuns` of `releases.rs` at that tag), with the
/// runs of another node.
const V0_27_0_RELEASES: &str = r#"{
  "own": { "firstRan": { "0.27.0": "2026-12-29T00:00:00Z" }, "days": ["2026-12-29"] },
  "others": {
    "http://127.0.0.1:4791": {
      "firstRan": { "0.26.0": "2026-12-28T00:00:00Z", "0.27.0": "2026-12-29T00:00:00Z" },
      "days": ["2026-12-28", "2026-12-29"]
    }
  }
}"#;

#[test]
fn a_release_book_v0_27_0_wrote_is_read() {
    let result = damaged("alice", |data| {
        std::fs::write(data.join("releases.json"), V0_27_0_RELEASES).unwrap();
        let book = DataDir::new(data.to_owned()).release_book().unwrap();
        assert_eq!(book.own.first_ran["0.27.0"], "2026-12-29T00:00:00Z");
        assert_eq!(book.others["http://127.0.0.1:4791"].days.len(), 2);
    });
    assert_eq!(result, Ok(1));
}

#[test]
fn a_release_book_the_node_cannot_read_fails() {
    let error = damaged("alice", |data| {
        std::fs::write(data.join("releases.json"), "{\"own\": 5}").unwrap();
    })
    .unwrap_err();
    assert!(error.contains("releases.json does not read"), "{error}");
}

#[test]
fn a_release_book_with_a_field_the_node_does_not_know_fails() {
    let error = damaged("alice", |data| {
        let hand_written = V0_27_0_RELEASES.replacen("\"days\"", "\"ranOn\"", 1);
        std::fs::write(data.join("releases.json"), hand_written).unwrap();
    })
    .unwrap_err();
    assert!(error.contains("and the node reads"), "{error}");
}
