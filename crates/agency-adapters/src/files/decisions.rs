//! The log of the decisions this node took, bounded.
use super::{write_json, DataDir};
use crate::strict_read::read_one_strict;
use agency_core::decisions::DecisionRecord;
use agency_core::ports::DecisionLogStore;
use agency_core::Result;

/// How many decisions the log keeps; older ones are dropped.
const DECISION_LOG_SIZE: usize = 500;

impl DataDir {
    /// Every record of the decision log, oldest first: none when the node has not logged one, and an error when the
    /// file is there and cannot be read.
    fn decision_records(&self) -> Result<Vec<DecisionRecord>> {
        Ok(read_one_strict(&self.0.join("decisions.json"))?.unwrap_or_default())
    }
}

impl DecisionLogStore for DataDir {
    fn append_decision(&self, record: &DecisionRecord) -> Result<()> {
        let path = self.0.join("decisions.json");
        let mut records = self.decision_records()?;
        records.push(record.clone());
        let keep = records.len().saturating_sub(DECISION_LOG_SIZE);
        write_json(&path, &records[keep..])
    }

    fn recent_decisions(&self, limit: usize) -> Result<Vec<DecisionRecord>> {
        Ok(self
            .decision_records()?
            .into_iter()
            .rev()
            .take(limit)
            .collect())
    }

    fn replace_decision(&self, record: &DecisionRecord) -> Result<()> {
        let path = self.0.join("decisions.json");
        let mut records = self.decision_records()?;
        let Some(kept) = records.iter_mut().find(|one| one.id == record.id) else {
            return Ok(());
        };
        *kept = record.clone();
        write_json(&path, &records)
    }
}
