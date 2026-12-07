//! The invite records and the claim links.
use super::{remove, write_json, DataDir};
use agency_core::claims::ClaimRecord;
use agency_core::invites::InviteRecord;
use agency_core::ports::{ClaimStore, InviteStore};
use agency_core::Result;

impl InviteStore for DataDir {
    fn load_invite(&self, digest: &str) -> Result<Option<InviteRecord>> {
        crate::strict_read::read_one_strict(&self.dir("invites").join(format!("{digest}.json")))
    }

    fn save_invite(&self, digest: &str, record: &InviteRecord) -> Result<()> {
        write_json(&self.dir("invites").join(format!("{digest}.json")), record)
    }

    /// Every file of `invites/`, named by the digest it holds.
    fn invites(&self) -> Result<Vec<(String, InviteRecord)>> {
        crate::strict_read::read_named_strict(&self.dir("invites"), |_| true)
    }
}

impl ClaimStore for DataDir {
    fn load_claim(&self, digest: &str) -> Result<Option<ClaimRecord>> {
        crate::strict_read::read_one_strict(&self.dir("claims").join(format!("{digest}.json")))
    }

    /// Every file of `claims/`, named by the digest it holds.
    fn claims(&self) -> Result<Vec<(String, ClaimRecord)>> {
        crate::strict_read::read_named_strict(&self.dir("claims"), |_| true)
    }

    fn save_claim(&self, digest: &str, record: &ClaimRecord) -> Result<()> {
        write_json(&self.dir("claims").join(format!("{digest}.json")), record)
    }

    fn remove_claim(&self, digest: &str) -> Result<()> {
        remove(&self.dir("claims").join(format!("{digest}.json")))
    }
}
