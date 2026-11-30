//! Fictional inbox behavior for the disposable desktop prototype, not wire types.
mod fixtures;
mod search;
mod state;

pub use fixtures::requests;
pub use search::{Filters, Scope, highlights, matching_excerpt};
pub use state::{Inbox, ReadState};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Kind {
    Decision,
    Question,
    Signature,
}

impl Kind {
    pub const ALL: [Self; 3] = [Self::Decision, Self::Question, Self::Signature];

    pub fn label(self) -> &'static str {
        match self {
            Self::Decision => "Needs a decision",
            Self::Question => "Questions",
            Self::Signature => "Needs a signature",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Decision => "decisions",
            Self::Question => "questions",
            Self::Signature => "signatures",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub id: String,
    pub kind: Kind,
    pub title: String,
    pub body: String,
    pub org: String,
    pub team: String,
    pub author: String,
    pub posts: Vec<String>,
    pub new_reply: bool,
}

#[cfg(test)]
mod tests;
