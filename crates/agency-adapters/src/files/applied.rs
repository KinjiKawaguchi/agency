//! The ids of the envelopes applied and the priority decisions last applied, each kept for the replay window.
use super::{write_json, DataDir};
use crate::strict_read::read_one_strict;
use agency_core::ports::AppliedLog;
use agency_core::Result;
use agency_proto::{EnvelopeId, Id};
use std::collections::BTreeMap;
use std::path::PathBuf;

impl DataDir {
    fn applied_path(&self) -> PathBuf {
        self.0.join("applied.json")
    }

    /// The ids applied within their window, with when: none when the node has applied none, and an error when the
    /// file is there and cannot be read.
    fn applied(&self) -> Result<BTreeMap<String, String>> {
        Ok(read_one_strict(&self.applied_path())?.unwrap_or_default())
    }

    fn prioritized_path(&self) -> PathBuf {
        self.0.join("prioritized.json")
    }

    /// The `at` of the last priority decision applied to each ticket, under `<org>/<team>/<target>` (none of
    /// the three holds a `/`).
    fn prioritized(&self) -> Result<BTreeMap<String, String>> {
        Ok(read_one_strict(&self.prioritized_path())?.unwrap_or_default())
    }
}

impl AppliedLog for DataDir {
    fn is_applied(&self, id: &EnvelopeId) -> Result<bool> {
        Ok(self.applied()?.contains_key(id.as_str()))
    }

    fn record_applied(&self, id: &EnvelopeId, at: &str) -> Result<()> {
        let mut applied = self.applied()?;
        // What was applied longer ago than an envelope can be sent again is dropped as a new one is written, so
        // the file (read and written for each decision) holds the ids of the window and not of every decision.
        if let Some(now) = agency_proto::clock::parse(at) {
            applied
                .retain(|_, recorded| agency_proto::envelope::is_still_replayable(recorded, now));
        }
        applied.insert(id.as_str().to_owned(), at.to_owned());
        write_json(&self.applied_path(), &applied)
    }

    fn forget_applied(&self, id: &EnvelopeId) -> Result<()> {
        let mut applied = self.applied()?;
        applied.remove(id.as_str());
        write_json(&self.applied_path(), &applied)
    }

    fn last_prioritized(&self, org: &Id, team: &Id, target: &str) -> Result<Option<String>> {
        Ok(self
            .prioritized()?
            .remove(&format!("{org}/{team}/{target}")))
    }

    fn record_prioritized(
        &self,
        org: &Id,
        team: &Id,
        target: &str,
        at: &str,
        now: &str,
    ) -> Result<()> {
        let mut prioritized = self.prioritized()?;
        // A record is kept only while an envelope older than it could still be accepted: after the replay
        // window any such envelope is refused as expired first, so the record decides nothing.
        if let Some(now) = agency_proto::clock::parse(now) {
            prioritized
                .retain(|_, recorded| agency_proto::envelope::is_still_replayable(recorded, now));
        }
        prioritized.insert(format!("{org}/{team}/{target}"), at.to_owned());
        write_json(&self.prioritized_path(), &prioritized)
    }
}
