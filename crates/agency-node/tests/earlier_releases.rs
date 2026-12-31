//! Today's node on the data directories that earlier releases wrote (`testdata/releases/<tag>/data/<node>/`,
//! made by `scripts/release/snapshot-data.sh`). Upgrades are forward-only (docs/compatibility.md, "Node data
//! and configuration"), so each directory must open, its org definitions must verify, and everything the
//! release kept in it must read. A file today's code cannot parse is skipped by the stores, so the check
//! counts what is on disk against what the stores give back, and refuses a file it has no check for.
use agency_core::ports::OrgStore;
use std::collections::BTreeSet;

#[path = "earlier_releases/bound_readers.rs"]
mod bound_readers;
#[path = "earlier_releases/checks.rs"]
mod checks;
#[path = "earlier_releases/counters.rs"]
mod counters;
#[path = "earlier_releases/damaged_entries.rs"]
mod damaged_entries;
#[path = "earlier_releases/damaged_orgs.rs"]
mod damaged_orgs;
#[path = "earlier_releases/later_files.rs"]
mod later_files;
#[path = "earlier_releases/release_book.rs"]
mod release_book;
#[path = "earlier_releases/snapshot_files.rs"]
mod snapshot_files;

use checks::read_everything;
use snapshot_files::{
    copy_of, damaged, file_name, id, json_files, parse_file, recovery_start_of, rewrite, snapshots,
    sorted_entries, stem, taken_of, version_of,
};

#[test]
fn a_release_is_kept_to_be_read() {
    let found = snapshots();
    assert!(!found.is_empty(), "no snapshot is kept");
    // Each kept release has the data of both nodes of its run.
    let tags: BTreeSet<&str> = found.iter().map(|(tag, _, _)| tag.as_str()).collect();
    for tag in tags {
        let nodes: BTreeSet<&str> = found
            .iter()
            .filter(|(kept, _, _)| kept == tag)
            .map(|(_, node, _)| node.as_str())
            .collect();
        assert_eq!(nodes, BTreeSet::from(["alice", "bob"]), "{tag}");
    }
}

#[tokio::test]
async fn today_s_node_reads_what_each_earlier_release_wrote() {
    for (tag, node, path) in snapshots() {
        let copy = copy_of(&path);
        let decisions = read_everything(copy.path())
            .await
            .unwrap_or_else(|error| panic!("{tag}/{node}: {error}"));
        if node == "alice" {
            assert_eq!(
                decisions, 1,
                "{tag}/alice kept the decision of the sequence"
            );
        }
    }
}

/// Every org an earlier release kept can move to units: its current version lifts (no department and team share
/// an id) and the lift is a valid definition, within the limits of units. The move itself is signed by the root
/// key, which a snapshot does not keep, so its rule is pinned by the vectors of `agency-proto` instead.
#[test]
fn every_org_an_earlier_release_kept_can_move_to_units() {
    for (tag, node, path) in snapshots() {
        let data = agency_adapters::files::DataDir::new(path.clone());
        for doc in OrgStore::read_orgs(&data).unwrap() {
            let org = &doc.body.org;
            let lifted = agency_proto::org_units::lift(&doc.body)
                .unwrap_or_else(|error| panic!("{tag}/{node}: {org} does not lift: {error}"));
            lifted.validate().unwrap_or_else(|error| {
                panic!("{tag}/{node}: the lift of {org} is not valid: {error}")
            });
            assert_eq!(
                lifted.teams().collect::<Vec<_>>(),
                doc.body.teams().collect::<Vec<_>>(),
                "{tag}/{node}: {org}'s teams read the same"
            );
        }
    }
}
