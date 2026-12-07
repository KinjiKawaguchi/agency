//! The changes held for the root key and the joins that wait for the root's node.
use super::{remove, write_json, DataDir};
use agency_core::pending_root::{PendingRootChange, WaitingJoin};
use agency_core::ports::PendingRootStore;
use agency_core::Result;
use agency_proto::Id;
use sha2::Digest;
use std::path::PathBuf;

impl DataDir {
    /// A held change's file, named by the SHA-256 of its handle: a handle is only ever compared, never
    /// listed in a path an error could show.
    fn pending_root_path(&self, id: &str) -> PathBuf {
        let name: String = sha2::Sha256::digest(id.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        self.dir("pending-root").join(format!("{name}.json"))
    }
}

impl PendingRootStore for DataDir {
    fn put_pending_root(&self, change: &PendingRootChange) -> Result<()> {
        write_json(&self.pending_root_path(&change.id), change)
    }

    fn pending_roots(&self) -> Result<Vec<PendingRootChange>> {
        crate::strict_read::read_all_strict(&self.dir("pending-root"), |_| true)
    }

    fn remove_pending_root(&self, id: &str) -> Result<()> {
        remove(&self.pending_root_path(id))
    }

    fn put_waiting_join(&self, join: &WaitingJoin) -> Result<()> {
        write_json(
            &self.dir("waiting-joins").join(format!("{}.json", join.org)),
            join,
        )
    }

    fn waiting_joins(&self) -> Result<Vec<WaitingJoin>> {
        crate::strict_read::read_all_strict(&self.dir("waiting-joins"), |_| true)
    }

    fn remove_waiting_join(&self, org: &Id) -> Result<()> {
        remove(&self.dir("waiting-joins").join(format!("{org}.json")))
    }
}
