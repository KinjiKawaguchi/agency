use desktop_client::talk::Entry;

/// A message of the person's that the node took and that the conversation, as last read, does not hold yet. It stays on
/// the page where it was written from, until the node's own copy (the entry with this id) is read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SentMessage {
    /// The id the app made for the message: the node's copy has the same one.
    pub id: String,
    /// When the message was made, in the form the node gives its entries' times.
    pub at: String,
    pub text: String,
}

/// The messages the node took whose copies have not been read yet, oldest first.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SentMessages(Vec<SentMessage>);

impl SentMessages {
    pub fn new() -> Self {
        Self::default()
    }

    /// These and `message`: a message of an id already here is not added twice.
    pub fn with(&self, message: SentMessage) -> Self {
        if self.0.iter().any(|one| one.id == message.id) {
            return self.clone();
        }
        Self(self.0.iter().cloned().chain([message]).collect())
    }

    /// Those the conversation does not hold: the ones whose copies `entries` carry are left out.
    pub fn awaiting(&self, entries: &[Entry]) -> Self {
        Self(
            self.0
                .iter()
                .filter(|one| entries.iter().all(|entry| entry.id() != one.id))
                .cloned()
                .collect(),
        )
    }

    pub fn as_slice(&self) -> &[SentMessage] {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
