//! Where a team's node keeps the messages to agents it took and its teams' conversations (`docs/data.md`): the ids of
//! the messages taken, for a message's replay window only, and one file of each team's conversations. Both are read
//! by the node's account only, and no log line holds a message's or a reply's text.
use crate::files::{read_json, write_json, DataDir};
use agency_core::conversations::{ConversationMarks, ConversationRecord};
use agency_core::error::Result;
use agency_core::ports::ConversationStore;
use agency_proto::{EnvelopeId, Id};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The ids of the messages this node took, with when.
const MESSAGES_TAKEN: &str = "messages-taken.json";
/// One file of conversations for each team this node runs: `conversations/<org>/<team>.json`.
const CONVERSATIONS: &str = "conversations";

impl DataDir {
    fn taken_path(&self) -> PathBuf {
        self.root().join(MESSAGES_TAKEN)
    }

    fn taken(&self) -> BTreeMap<String, String> {
        read_json(&self.taken_path()).unwrap_or_default()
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

impl ConversationStore for DataDir {
    fn is_message_taken(&self, id: &EnvelopeId) -> bool {
        self.taken().contains_key(id.as_str())
    }

    fn record_message_taken(&self, id: &EnvelopeId, at: &str) -> Result<()> {
        let mut taken = self.taken();
        // A message's id is kept only while a copy of it could still be taken (an hour and five minutes): after that
        // a copy is refused as expired before this record is asked, so the file holds the ids of that window only.
        if let Some(now) = agency_proto::clock::parse(at) {
            taken.retain(|_, recorded| agency_proto::message::is_still_replayable(recorded, now));
        }
        taken.insert(id.as_str().to_owned(), at.to_owned());
        write_json(&self.taken_path(), &taken)
    }

    fn forget_message_taken(&self, id: &EnvelopeId) -> Result<()> {
        let mut taken = self.taken();
        taken.remove(id.as_str());
        write_json(&self.taken_path(), &taken)
    }

    fn conversation(&self, org: &Id, team: &Id) -> Vec<ConversationRecord> {
        read_json(&self.conversation_path(org, team)).unwrap_or_default()
    }

    fn save_conversation(&self, org: &Id, team: &Id, records: &[ConversationRecord]) -> Result<()> {
        write_json(&self.conversation_path(org, team), records)
    }

    fn conversation_marks(&self, org: &Id, team: &Id) -> ConversationMarks {
        read_json(&self.marks_path(org, team)).unwrap_or_default()
    }

    fn save_conversation_marks(
        &self,
        org: &Id,
        team: &Id,
        marks: &ConversationMarks,
    ) -> Result<()> {
        write_json(&self.marks_path(org, team), marks)
    }
}
