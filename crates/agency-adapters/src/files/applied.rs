//! The ids of the envelopes applied and the priority decisions last applied, each kept for the replay window.
use super::{write_json, DataDir};
use crate::strict_read::read_one_strict;
use agency_core::ports::{AppliedLog, TakenEnvelope};
use agency_core::Result;
use agency_proto::{EnvelopeId, Id};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The entries beside an id whose envelope is being applied, or was when the node stopped: entries of the same file, so
/// that the id and its mark are written at once, and ones that a release which knows no marks reads over.
const IN_HAND: &str = "in-hand:";
const CUT_SHORT: &str = "cut-short:";
/// The entry of an id whose envelope the runtime was handed and gave no answer to. The id itself is not in the file then, so
/// that a release which does not know this mark takes the next copy as a first one.
const UNANSWERED: &str = "unanswered:";

fn marked(mark: &str, id: &EnvelopeId) -> String {
    format!("{mark}{}", id.as_str())
}

/// `applied` without any mark of `id`, and the time the last of them held: when the runtime was first handed it.
fn without_marks(
    applied: BTreeMap<String, String>,
    id: &EnvelopeId,
) -> (BTreeMap<String, String>, Option<String>) {
    let marks = [IN_HAND, CUT_SHORT, UNANSWERED].map(|mark| marked(mark, id));
    let since = marks.iter().find_map(|mark| applied.get(mark).cloned());
    let rest = applied
        .into_iter()
        .filter(|(key, _)| !marks.contains(key))
        .collect();
    (rest, since)
}

/// The entry that names the whole signed envelope an id was recorded for, by its digest. It stays for as long as its id.
const DOCUMENT: &str = "document:";

fn document_key(id: &EnvelopeId, document: &str) -> String {
    format!("{DOCUMENT}{}:{document}", id.as_str())
}

/// `applied` without the document recorded for `id`.
fn without_document(
    applied: BTreeMap<String, String>,
    id: &EnvelopeId,
) -> BTreeMap<String, String> {
    let prefix = document_key(id, "");
    let entries = applied.into_iter();
    entries
        .filter(|(key, _)| !key.starts_with(&prefix))
        .collect()
}

/// How far the envelope with this id is, in the record as it was read.
fn state_in(applied: &BTreeMap<String, String>, id: &EnvelopeId) -> Option<TakenEnvelope> {
    let marked_at = |mark: &str| applied.get(&marked(mark, id)).cloned();
    if !applied.contains_key(id.as_str()) {
        return marked_at(UNANSWERED).map(|since| TakenEnvelope::Unanswered { since });
    }
    // The id says more than the mark of an unanswered one: a release that does not know it took a later copy.
    Some(if let Some(since) = marked_at(CUT_SHORT) {
        TakenEnvelope::CutShort { since }
    } else if marked_at(IN_HAND).is_some() {
        TakenEnvelope::InHand
    } else {
        TakenEnvelope::Applied
    })
}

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

    fn task_changes_path(&self) -> PathBuf {
        self.0.join("task-changes.json")
    }

    /// The `at` of the last `setStatus` and `assign` applied to each task, under `<org>/<team>/<op>/<target>`
    /// (none of the four holds a `/`).
    fn task_changes(&self) -> Result<BTreeMap<String, String>> {
        Ok(read_one_strict(&self.task_changes_path())?.unwrap_or_default())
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

    fn record_applying(&self, id: &EnvelopeId, document: &str, at: &str) -> Result<()> {
        let (applied, since) = without_marks(self.applied()?, id);
        let mut applied = without_document(applied, id);
        // What was applied longer ago than an envelope can be sent again is dropped as a new one is written, so
        // the file (read and written for each decision) holds the ids of the window and not of every decision.
        if let Some(now) = agency_proto::clock::parse(at) {
            applied
                .retain(|_, recorded| agency_proto::envelope::is_still_replayable(recorded, now));
        }
        applied.insert(id.as_str().to_owned(), at.to_owned());
        applied.insert(document_key(id, document), at.to_owned());
        applied.insert(marked(IN_HAND, id), since.unwrap_or_else(|| at.to_owned()));
        write_json(&self.applied_path(), &applied)
    }

    fn envelope_taken(&self, id: &EnvelopeId) -> Result<Option<TakenEnvelope>> {
        Ok(state_in(&self.applied()?, id))
    }

    fn document_taken(&self, id: &EnvelopeId, document: &str) -> Result<Option<TakenEnvelope>> {
        let applied = self.applied()?;
        let is_same = applied.contains_key(&document_key(id, document));
        Ok(is_same.then(|| state_in(&applied, id)).flatten())
    }

    fn settle_applying(&self, id: &EnvelopeId) -> Result<()> {
        let (mut applied, since) = without_marks(self.applied()?, id);
        if let Some(since) = since {
            applied.entry(id.as_str().to_owned()).or_insert(since);
        }
        write_json(&self.applied_path(), &applied)
    }

    fn cut_short_applying(&self, is_in_hand: &dyn Fn(&str) -> bool) -> Result<()> {
        let applied = self.applied()?;
        let cut = |key: &str| {
            let id = key.strip_prefix(IN_HAND).filter(|id| !is_in_hand(id))?;
            Some(format!("{CUT_SHORT}{id}"))
        };
        if !applied.keys().any(|key| cut(key).is_some()) {
            return Ok(());
        }
        let told: BTreeMap<String, String> = applied
            .into_iter()
            .map(|(key, at)| (cut(&key).unwrap_or(key), at))
            .collect();
        write_json(&self.applied_path(), &told)
    }

    fn cut_short(&self, id: &EnvelopeId) -> Result<()> {
        let (mut applied, since) = without_marks(self.applied()?, id);
        if let Some(since) = since {
            applied
                .entry(id.as_str().to_owned())
                .or_insert_with(|| since.clone());
            applied.insert(marked(CUT_SHORT, id), since);
        }
        write_json(&self.applied_path(), &applied)
    }

    fn leave_unanswered(&self, id: &EnvelopeId) -> Result<()> {
        let (mut applied, since) = without_marks(self.applied()?, id);
        applied.remove(id.as_str());
        if let Some(since) = since {
            applied.insert(marked(UNANSWERED, id), since);
        }
        write_json(&self.applied_path(), &applied)
    }

    fn forget_applied(&self, id: &EnvelopeId) -> Result<()> {
        let (applied, _) = without_marks(self.applied()?, id);
        let mut applied = without_document(applied, id);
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

    fn last_task_change(
        &self,
        org: &Id,
        team: &Id,
        op: &str,
        target: &str,
    ) -> Result<Option<String>> {
        Ok(self
            .task_changes()?
            .remove(&format!("{org}/{team}/{op}/{target}")))
    }

    fn record_task_change(
        &self,
        org: &Id,
        team: &Id,
        op: &str,
        target: &str,
        at: &str,
        now: &str,
    ) -> Result<()> {
        let mut changes = self.task_changes()?;
        // Kept as the priorities' records are: only while an envelope older than one could still be accepted.
        if let Some(now) = agency_proto::clock::parse(now) {
            changes
                .retain(|_, recorded| agency_proto::envelope::is_still_replayable(recorded, now));
        }
        changes.insert(format!("{org}/{team}/{op}/{target}"), at.to_owned());
        write_json(&self.task_changes_path(), &changes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: &str = "2026-12-01T12:00:00Z";
    const DOC: &str = "ab12";
    const AFTER_ITS_WINDOW: &str = "2026-12-08T12:06:00Z";
    const LATER: &str = "2026-12-01T12:05:00Z";

    fn log() -> (tempfile::TempDir, DataDir, EnvelopeId) {
        let dir = tempfile::tempdir().unwrap();
        let data = DataDir::new(dir.path().to_owned());
        (dir, data, EnvelopeId::from_bytes([1; 16]))
    }

    fn since(taken: Option<TakenEnvelope>) -> Option<String> {
        match taken {
            Some(TakenEnvelope::CutShort { since } | TakenEnvelope::Unanswered { since }) => {
                Some(since)
            }
            _ => None,
        }
    }

    #[test]
    fn the_time_of_the_first_call_stays_through_every_later_mark() {
        let (_dir, data, id) = log();
        data.record_applying(&id, DOC, FIRST).unwrap();
        data.leave_unanswered(&id).unwrap();
        let taken = data.envelope_taken(&id).unwrap();
        assert!(matches!(taken, Some(TakenEnvelope::Unanswered { .. })));
        data.record_applying(&id, DOC, LATER).unwrap();
        assert_eq!(
            data.envelope_taken(&id).unwrap(),
            Some(TakenEnvelope::InHand)
        );
        data.cut_short_applying(&|_| false).unwrap();
        let taken = data.envelope_taken(&id).unwrap();
        assert!(matches!(taken, Some(TakenEnvelope::CutShort { .. })));
        assert_eq!(since(taken).as_deref(), Some(FIRST));
        data.record_applying(&id, DOC, LATER).unwrap();
        data.cut_short(&id).unwrap();
        let taken = data.envelope_taken(&id).unwrap();
        assert_eq!(since(taken).as_deref(), Some(FIRST));
    }

    #[test]
    fn one_that_was_unanswered_ends_as_applied_or_is_let_go_whole() {
        let (_dir, data, id) = log();
        data.record_applying(&id, DOC, FIRST).unwrap();
        data.leave_unanswered(&id).unwrap();
        data.settle_applying(&id).unwrap();
        assert_eq!(
            data.envelope_taken(&id).unwrap(),
            Some(TakenEnvelope::Applied)
        );
        assert_eq!(data.applied().unwrap().len(), 2, "no mark is left");
        data.forget_applied(&id).unwrap();
        assert!(data.applied().unwrap().is_empty());
    }

    /// A release that does not know the mark reads the ids alone: it takes the next copy as a first one, as it always did.
    #[test]
    fn one_that_is_unanswered_is_not_among_the_ids_that_were_applied() {
        let (_dir, data, id) = log();
        data.record_applying(&id, DOC, FIRST).unwrap();
        data.leave_unanswered(&id).unwrap();
        assert!(!data.is_applied(&id).unwrap());
        data.cut_short(&id).unwrap();
        assert!(data.is_applied(&id).unwrap());
    }

    /// Such a release applies the next copy, and leaves the mark it does not know beside the id.
    #[test]
    fn one_that_an_older_release_applied_since_is_applied() {
        let (_dir, data, id) = log();
        data.record_applying(&id, DOC, FIRST).unwrap();
        data.leave_unanswered(&id).unwrap();
        let mut applied = data.applied().unwrap();
        applied.insert(id.as_str().to_owned(), LATER.to_owned());
        write_json(&data.applied_path(), &applied).unwrap();
        assert_eq!(
            data.envelope_taken(&id).unwrap(),
            Some(TakenEnvelope::Applied)
        );
    }

    #[test]
    fn only_the_document_an_id_was_recorded_for_is_told_how_far_it_is() {
        let (_dir, data, id) = log();
        data.record_applying(&id, DOC, FIRST).unwrap();
        assert_eq!(
            data.document_taken(&id, DOC).unwrap(),
            Some(TakenEnvelope::InHand)
        );
        for leave in [
            DataDir::leave_unanswered,
            DataDir::cut_short,
            DataDir::settle_applying,
        ] {
            leave(&data, &id).unwrap();
            let taken = data.envelope_taken(&id).unwrap();
            assert!(taken.is_some());
            assert_eq!(data.document_taken(&id, DOC).unwrap(), taken);
            for other in ["", "ab1", "ab123", "cd34"] {
                assert_eq!(data.document_taken(&id, other).unwrap(), None, "{other}");
            }
        }
        let other = EnvelopeId::from_bytes([2; 16]);
        assert_eq!(data.document_taken(&other, DOC).unwrap(), None);
    }

    #[test]
    fn a_document_is_kept_for_as_long_as_its_id() {
        let (_dir, data, id) = log();
        data.record_applying(&id, DOC, FIRST).unwrap();
        data.record_applying(&id, "cd34", LATER).unwrap();
        let earlier = data.document_taken(&id, DOC).unwrap();
        assert_eq!(earlier, None, "another document has the id now");
        data.forget_applied(&id).unwrap();
        assert!(data.applied().unwrap().is_empty());
        data.record_applying(&id, DOC, FIRST).unwrap();
        let other = EnvelopeId::from_bytes([2; 16]);
        data.record_applying(&other, DOC, AFTER_ITS_WINDOW).unwrap();
        let kept = data.applied().unwrap();
        assert!(
            kept.keys().all(|key| key.contains(other.as_str())),
            "{kept:?}"
        );
    }
}
