//! Where a team's node keeps the messages to agents it took and its teams' conversations (`docs/data.md`): the ids of
//! the messages taken, for a message's replay window only, one file of each team's conversations, and the agent messages
//! sent and taken. All are read by the node's account only, and no log line holds a message's or a reply's text.
use crate::files::{write_json, DataDir};
use crate::strict_read::read_one_strict;
use agency_core::agent_messages::{CopiedMessage, DroppedCopies, SentRecord, TakenRecord};
use agency_core::conversations::{ConversationMarks, ConversationReads, ConversationRecord};
use agency_core::error::Result;
use agency_core::ports::{ConversationStore, TakenMessage};
use agency_proto::{EnvelopeId, Id};
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The ids of the messages this node took, with when.
const MESSAGES_TAKEN: &str = "messages-taken.json";
/// What the account has read of its conversations, and when the node began keeping read marks.
const CONVERSATION_READS: &str = "conversation-reads.json";
/// One file of conversations for each team this node runs: `conversations/<org>/<team>.json`.
const CONVERSATIONS: &str = "conversations";
/// The agent messages of an org: `agent-messages/<org>/sent.json`, and `agent-messages/<org>/<team>.taken.json` for
/// each team this node runs.
const AGENT_MESSAGES: &str = "agent-messages";

/// The entry beside an id that is being handed to a runtime: an entry of the same file, so that both are written at
/// once, and one that a release which knows no marks reads over.
fn in_hand_key(id: &EnvelopeId) -> String {
    format!("in-hand:{}", id.as_str())
}

/// What the file at `path` holds, the default when the node keeps none, and an error that names the file when it is there
/// and cannot be read or parsed: never the default for a file that could not be read.
fn kept_or_empty<T: DeserializeOwned + Default>(path: &Path) -> Result<T> {
    Ok(read_one_strict(path)?.unwrap_or_default())
}

impl DataDir {
    fn taken_path(&self) -> PathBuf {
        self.root().join(MESSAGES_TAKEN)
    }

    /// The ids of the messages taken within their window, with when: none when the node took none, and an error when
    /// the file is there and cannot be read.
    fn taken(&self) -> Result<BTreeMap<String, String>> {
        Ok(read_one_strict(&self.taken_path())?.unwrap_or_default())
    }

    /// The ids taken, those a copy could still come of, with `more` written beside them in one write. An id is kept only
    /// while a copy of it could still be taken (an hour and five minutes): after that a copy is refused as expired
    /// before this record is asked, so the file holds the ids of that window only.
    fn add_taken(&self, more: &[String], at: &str) -> Result<()> {
        let now = agency_proto::clock::parse(at);
        let is_kept = |recorded: &str| {
            now.is_none_or(|now| agency_proto::message::is_still_replayable(recorded, now))
        };
        let taken: BTreeMap<String, String> = self
            .taken()?
            .into_iter()
            .filter(|(_, recorded)| is_kept(recorded))
            .chain(more.iter().map(|key| (key.clone(), at.to_owned())))
            .collect();
        write_json(&self.taken_path(), &taken)
    }

    /// The ids taken without the entries `gone`.
    fn drop_taken(&self, gone: &[String]) -> Result<()> {
        let mut taken = self.taken()?;
        taken.retain(|key, _| !gone.contains(key));
        write_json(&self.taken_path(), &taken)
    }

    fn conversation_path(&self, org: &Id, team: &Id) -> PathBuf {
        self.root()
            .join(CONVERSATIONS)
            .join(org.as_str())
            .join(format!("{team}.json"))
    }

    /// Beside a team's file: `conversations/<org>/<team>.marks.json`.
    fn marks_path(&self, org: &Id, team: &Id) -> PathBuf {
        self.root()
            .join(CONVERSATIONS)
            .join(org.as_str())
            .join(format!("{team}.marks.json"))
    }
}

impl DataDir {
    fn agent_messages_path(&self, org: &Id, name: &str) -> PathBuf {
        self.root()
            .join(AGENT_MESSAGES)
            .join(org.as_str())
            .join(name)
    }

    /// The records of the agent messages this node took for `team`: `agent-messages/<org>/<team>.taken.json`.
    fn taken_records_path(&self, org: &Id, team: &Id) -> PathBuf {
        self.agent_messages_path(org, &format!("{team}.taken.json"))
    }

    /// The record of the agent message `id` that this node took for `team`, for `agency agent-message-record`: `None`
    /// when it keeps none, and why the file cannot be read otherwise, never `None` for a file it could not read.
    pub fn agent_message_record(
        &self,
        org: &Id,
        team: &Id,
        id: &EnvelopeId,
    ) -> std::result::Result<Option<TakenRecord>, String> {
        let records = self
            .agent_messages_taken(org, team)
            .map_err(|error| error.message)?;
        Ok(records.into_iter().find(|record| &record.id == id))
    }
}

impl ConversationStore for DataDir {
    fn is_message_taken(&self, id: &EnvelopeId) -> Result<bool> {
        Ok(self.taken()?.contains_key(id.as_str()))
    }

    fn record_message_taken(&self, id: &EnvelopeId, at: &str) -> Result<()> {
        self.add_taken(&[id.as_str().to_owned()], at)
    }

    fn record_message_in_hand(&self, id: &EnvelopeId, at: &str) -> Result<()> {
        self.add_taken(&[id.as_str().to_owned(), in_hand_key(id)], at)
    }

    fn message_taken(&self, id: &EnvelopeId) -> Result<Option<TakenMessage>> {
        let taken = self.taken()?;
        let state = if taken.contains_key(&in_hand_key(id)) {
            TakenMessage::InHand
        } else {
            TakenMessage::Settled
        };
        Ok(taken.contains_key(id.as_str()).then_some(state))
    }

    fn settle_message_in_hand(&self, id: &EnvelopeId) -> Result<()> {
        self.drop_taken(&[in_hand_key(id)])
    }

    fn forget_message_taken(&self, id: &EnvelopeId) -> Result<()> {
        self.drop_taken(&[id.as_str().to_owned(), in_hand_key(id)])
    }

    fn conversation(&self, org: &Id, team: &Id) -> Result<Vec<ConversationRecord>> {
        kept_or_empty(&self.conversation_path(org, team))
    }

    fn save_conversation(&self, org: &Id, team: &Id, records: &[ConversationRecord]) -> Result<()> {
        write_json(&self.conversation_path(org, team), records)
    }

    fn conversation_reads(&self) -> Result<Option<ConversationReads>> {
        read_one_strict(&self.root().join(CONVERSATION_READS))
    }

    fn save_conversation_reads(&self, reads: &ConversationReads) -> Result<()> {
        write_json(&self.root().join(CONVERSATION_READS), reads)
    }

    fn conversation_marks(&self, org: &Id, team: &Id) -> Result<ConversationMarks> {
        kept_or_empty(&self.marks_path(org, team))
    }

    fn save_conversation_marks(
        &self,
        org: &Id,
        team: &Id,
        marks: &ConversationMarks,
    ) -> Result<()> {
        write_json(&self.marks_path(org, team), marks)
    }

    fn agent_messages_sent(&self, org: &Id) -> Result<Vec<SentRecord>> {
        kept_or_empty(&self.agent_messages_path(org, "sent.json"))
    }

    fn save_agent_messages_sent(&self, org: &Id, records: &[SentRecord]) -> Result<()> {
        write_json(&self.agent_messages_path(org, "sent.json"), records)
    }

    fn agent_messages_taken(&self, org: &Id, team: &Id) -> Result<Vec<TakenRecord>> {
        kept_or_empty(&self.taken_records_path(org, team))
    }

    fn save_agent_messages_taken(
        &self,
        org: &Id,
        team: &Id,
        records: &[TakenRecord],
    ) -> Result<()> {
        write_json(&self.taken_records_path(org, team), records)
    }

    fn agent_message_copies(&self, org: &Id) -> Result<Vec<CopiedMessage>> {
        kept_or_empty(&self.agent_messages_path(org, "copies.json"))
    }

    fn save_agent_message_copies(&self, org: &Id, copies: &[CopiedMessage]) -> Result<()> {
        write_json(&self.agent_messages_path(org, "copies.json"), copies)
    }

    fn agent_message_copies_dropped(&self, org: &Id) -> Result<Vec<DroppedCopies>> {
        kept_or_empty(&self.agent_messages_path(org, "copies-dropped.json"))
    }

    fn save_agent_message_copies_dropped(&self, org: &Id, tally: &[DroppedCopies]) -> Result<()> {
        write_json(&self.agent_messages_path(org, "copies-dropped.json"), tally)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// A data directory holding `bytes` as its read marks.
    fn holding(bytes: &[u8]) -> (tempfile::TempDir, DataDir) {
        let dir = tempfile::tempdir().unwrap();
        let data = DataDir::new(dir.path().to_path_buf());
        std::fs::write(data.root().join(CONVERSATION_READS), bytes).unwrap();
        (dir, data)
    }

    /// Text that is often JSON, and often JSON close to the marks: a mark with a field of another type, a list, a
    /// number, cut short or not.
    fn content() -> impl Strategy<Value = Vec<u8>> {
        let near = prop_oneof![
            Just(r#"{"since":"2026-12-01T00:00:00Z","marks":{"acme/app/lead":{"id":"r-1","seq":"3"}}}"#.to_owned()),
            Just(r#"{"since":"2026-12-01T00:00:00Z","marks":{"acme/app/lead":{"id":"r-1","seq":3}}}"#.to_owned()),
            Just(r#"{"since":"2026-12-01T00:00:00Z"}"#.to_owned()),
            Just(r#"{"marks":{}}"#.to_owned()),
            Just("[]".to_owned()),
            Just("3".to_owned()),
        ];
        prop_oneof![
            (near, any::<usize>()).prop_map(|(text, cut)| {
                let bytes = text.into_bytes();
                let end = if cut % 2 == 0 {
                    bytes.len()
                } else {
                    cut % (bytes.len() + 1)
                };
                bytes[..end].to_vec()
            }),
            proptest::collection::vec(any::<u8>(), 0..64),
        ]
    }

    proptest! {
        /// Whatever the file holds, the marks are read only when the file parses as marks; any other content is an
        /// error that names the file, never "no marks yet", and reading it leaves the file as it was.
        #[test]
        fn a_file_of_marks_is_read_as_it_is_or_is_an_error_that_names_it(bytes in content()) {
            let (_dir, data) = holding(&bytes);
            let parsed = serde_json::from_slice::<ConversationReads>(&bytes).ok();
            match data.conversation_reads() {
                Ok(read) => prop_assert_eq!(read, Some(parsed.unwrap())),
                Err(error) => {
                    prop_assert!(parsed.is_none());
                    prop_assert!(error.to_string().contains("conversation-reads.json"), "{}", error);
                }
            }
            prop_assert_eq!(std::fs::read(data.root().join(CONVERSATION_READS)).unwrap(), bytes);
        }
    }

    #[test]
    fn no_file_of_marks_is_no_marks_yet_and_a_folder_in_its_place_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let data = DataDir::new(dir.path().to_path_buf());
        assert_eq!(data.conversation_reads().unwrap(), None);
        std::fs::create_dir(data.root().join(CONVERSATION_READS)).unwrap();
        assert!(data.conversation_reads().is_err());
    }
}
