//! Where the diagnostics the apps send are kept (docs/protocol.md, "Diagnostics"): an append of a checked batch
//! that stores nothing twice and nothing beyond the caps, and a read of the last ones.
use crate::error::Error;
use agency_proto::clock::OffsetDateTime;
use agency_proto::diagnostics::StoredDiagnostic;

/// What an append did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Appended {
    /// The payloads stored.
    pub accepted: u64,
    /// The payloads the store had already, which it did not store again.
    pub duplicates: u64,
}

/// Why a batch was not stored.
#[derive(Debug)]
pub enum NotAppended {
    /// A cap is reached (the payloads of a day, or the bytes in all): nothing of the batch was stored, and the sender
    /// may try again after this many seconds.
    Full { retry_after_seconds: u64 },
    /// The store could not be written.
    Failed(Error),
}

pub trait DiagnosticStore: Send + Sync {
    /// Stores the payloads that are new, one after the other, or none of them: a batch that would pass a cap is
    /// stored in no part. `now` is the node's time, which says which day and which retention apply.
    fn append(
        &self,
        now: OffsetDateTime,
        batch: Vec<StoredDiagnostic>,
    ) -> Result<Appended, NotAppended>;

    /// The last `count` diagnostics kept, newest last, none older than the retention.
    fn last(&self, now: OffsetDateTime, count: usize) -> Vec<StoredDiagnostic>;
}
