//! The search of the account's conversations (docs/protocol.md, "The list of conversations"): the list, with only the
//! agents whose name, team or kept entries hold the words, and for each the newest entry that does. The home node
//! searches what it keeps, never a team node's copy, and sends the words nowhere; nothing here logs them.
use super::client_reads::listed;
use super::hit_line::line_around;
use super::reads::id_of;
use super::{ConversationRecord, RecordEntry};
use crate::error::Result;
use crate::node::Node;
use agency_proto::conversation_answers::{ConversationList, LastEntryKind, SearchHit};
use agency_proto::Timestamp;

/// The words searched for, ready to be compared: both sides are lowercased with Unicode's default mapping and nothing
/// else is done to them, so a full-width and a half-width form, or hiragana and katakana, do not match each other.
pub(super) struct Needle {
    lowered: String,
    folded_lowered: String,
}

impl Needle {
    fn new(query: &str) -> Self {
        let folded = query.split_whitespace().collect::<Vec<_>>().join(" ");
        Self {
            lowered: query.to_lowercase(),
            folded_lowered: folded.to_lowercase(),
        }
    }

    /// Whether `text` holds the words.
    pub(super) fn matches(&self, text: &str) -> bool {
        text.to_lowercase().contains(&self.lowered)
    }

    /// The newest entry of the conversation `records` that holds the words, or none. A reply held back has no words kept
    /// to match, and an entry whose time cannot be read is not one a client could place.
    pub(super) fn hit_in(&self, records: &[&ConversationRecord]) -> Option<SearchHit> {
        records.iter().rev().find_map(|record| {
            let (text, kind) = match &record.entry {
                RecordEntry::Message { text, .. } => (text, LastEntryKind::Message),
                RecordEntry::Reply { text, .. } => (text, LastEntryKind::Reply),
                RecordEntry::Held { .. } => return None,
            };
            if !self.matches(text) {
                return None;
            }
            Some(SearchHit {
                id: id_of(&record.entry).to_owned(),
                at: Timestamp::parse(&record.at).ok()?,
                kind,
                text: line_around(text, &self.lowered, &self.folded_lowered),
            })
        })
    }
}

/// The list of conversations with only the agents whose `label`, `teamLabel` or kept entries hold `query`, in the
/// list's order, each with its `hit`. The teams the node could not read stay in `unavailable`: the search did not cover
/// them.
pub async fn conversation_search(node: &Node, query: &str) -> Result<ConversationList> {
    listed(node, Some(&Needle::new(query))).await
}
