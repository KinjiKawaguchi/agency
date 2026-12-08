use agency_proto::message::{MAX_TEXT, is_conversation_text};

/// Why a text is not one a message may carry. Refused, never cleaned up: what is sent is what was written.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DraftRefusal {
    /// Nothing, or only white space.
    Empty,
    /// More characters than `MAX_TEXT`.
    TooLong,
    /// A control character other than a line feed or a tab, or one that hides or reorders how a line reads.
    Hidden,
}

/// The words of a message to an agent that the protocol takes: made only by `check`, so a text that the node would
/// refuse as malformed is never signed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Draft(String);

impl Draft {
    /// `agency-proto`'s own rule (`is_conversation_text`) decides; this only says which way a refused text fails, for the
    /// words the person reads.
    pub fn check(text: &str) -> Result<Self, DraftRefusal> {
        if text.chars().count() > MAX_TEXT {
            return Err(DraftRefusal::TooLong);
        }
        if text.trim().is_empty() {
            return Err(DraftRefusal::Empty);
        }
        if !is_conversation_text(text, MAX_TEXT) {
            return Err(DraftRefusal::Hidden);
        }
        Ok(Self(text.to_owned()))
    }

    pub fn text(&self) -> &str {
        &self.0
    }

    pub fn into_text(self) -> String {
        self.0
    }
}

/// The most characters a message has, for the words that name it.
pub const MOST_CHARACTERS: usize = MAX_TEXT;
