//! `bound-readers.json`, the accounts whose reads must name this node (docs/data.md): the node reads the accounts that
//! are on disk. A release before v0.28.0 wrote none, so a file as v0.28.0 writes it is also written by hand, and is read
//! whichever snapshots are kept.
use super::{damaged, parse_file};
use agency_adapters::files::DataDir;
use agency_core::ports::BoundReaderStore;
use std::path::Path;

/// Reads the accounts through the node, when the data directory has the file.
pub(super) fn check(store: &dyn BoundReaderStore, data: &Path) -> Result<(), String> {
    let path = data.join("bound-readers.json");
    if !path.exists() {
        return Ok(());
    }
    let written = parse_file(&path)?;
    let read = store
        .bound_readers()
        .map_err(|error| format!("bound-readers.json does not read: {}", error.message))?;
    let read = serde_json::to_value(read).unwrap();
    if read != written {
        return Err(format!(
            "bound-readers.json holds {written} and the node reads {read}"
        ));
    }
    Ok(())
}

/// The accounts as v0.28.0 writes them: a list of account ids in order.
const V0_28_0_BOUND_READERS: &str = "[\n  \"bob\"\n]\n";

#[test]
fn the_accounts_v0_28_0_wrote_are_read() {
    let result = damaged("alice", |data| {
        std::fs::write(data.join("bound-readers.json"), V0_28_0_BOUND_READERS).unwrap();
        let read = DataDir::new(data.to_owned()).bound_readers().unwrap();
        let read: Vec<&str> = read.iter().map(|account| account.as_str()).collect();
        assert_eq!(read, ["bob"]);
    });
    assert_eq!(result, Ok(1));
}

#[test]
fn accounts_the_node_cannot_read_fail() {
    let error = damaged("alice", |data| {
        std::fs::write(data.join("bound-readers.json"), "{\"not\": \"a list\"}").unwrap();
    })
    .unwrap_err();
    assert!(
        error.contains("bound-readers.json does not read"),
        "{error}"
    );
}

#[test]
fn accounts_the_node_reads_differently_fail() {
    let error = damaged("alice", |data| {
        std::fs::write(data.join("bound-readers.json"), "[\"bob\", \"bob\"]").unwrap();
    })
    .unwrap_err();
    assert!(error.contains("and the node reads"), "{error}");
}
