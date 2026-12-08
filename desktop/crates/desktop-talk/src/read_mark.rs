use crate::Place;
use desktop_client::Error;
use std::collections::HashMap;

/// What the node answered to a read mark.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// It moved the mark and gave the count.
    Marked,
    /// The node refuses the account's read marks (403): no more are sent, and no count is drawn that it did not give.
    Refused,
    /// The conversation does not hold the entry (404): let go.
    NotHeld,
    /// Any other failure: silent. The entry stays as sent: it is tried again only for a newer entry, or once the
    /// conversation is opened again (`reopened`), never at the next start, so a node that always fails is asked once
    /// for each entry and each opening.
    Failed,
}

/// What the node's answer to a read mark is to the marks: only a 403 ends them (the account is not the owner), a 404 lets
/// the entry go, and everything else, a sign-in that is gone (401) included, is a failure that changes nothing here;
/// the sign-in flow is the page's to start, not this state's.
pub fn mark_outcome(answer: &Result<(), Error>) -> Outcome {
    match answer {
        Ok(()) => Outcome::Marked,
        Err(Error::NotAdmitted) => Outcome::Refused,
        Err(Error::Rejected(404)) => Outcome::NotHeld,
        Err(_) => Outcome::Failed,
    }
}

/// When the account's read mark of a conversation moves: to its newest entry, once that entry has been on the screen,
/// and once for each newest entry. The mark is the account's and the node keeps it for every client, so this keeps
/// nothing of its own but what it has sent. Keep one for each account; a switch of account starts a new one.
#[derive(Clone, Debug, Default)]
pub struct ReadMarks {
    sent: HashMap<Place, String>,
    is_refused: bool,
}

impl ReadMarks {
    pub fn new() -> Self {
        Self::default()
    }

    /// The entry to send now, with the state that remembers it was sent, or nothing: when the node does not count
    /// unread replies (`is_offered`), the end of the conversation is not on the screen, there is no entry, the entry
    /// was sent already, or the node has refused the account's read marks.
    pub fn start(
        &self,
        place: &Place,
        newest: Option<&str>,
        is_on_screen: bool,
        is_offered: bool,
    ) -> Option<(Self, String)> {
        let newest = newest?;
        let is_due = is_offered
            && is_on_screen
            && !self.is_refused
            && self.sent.get(place).map(String::as_str) != Some(newest);
        if !is_due {
            return None;
        }
        let mut sent = self.sent.clone();
        sent.insert(place.clone(), newest.to_owned());
        Some((
            // Only while the node has not refused: a refusal ends every start.
            Self {
                sent,
                is_refused: false,
            },
            newest.to_owned(),
        ))
    }

    /// What became of the send of `newest` for `place`. A failure changes nothing: the entry stays as sent.
    pub fn settled(&self, outcome: Outcome) -> Self {
        Self {
            is_refused: self.is_refused || outcome == Outcome::Refused,
            ..self.clone()
        }
    }

    /// The conversation is opened again: its newest entry is sent once more, whatever became of it before (one request
    /// for each opening, which the node answers with the same count).
    pub fn reopened(&self, place: &Place) -> Self {
        let mut sent = self.sent.clone();
        sent.remove(place);
        Self {
            sent,
            ..self.clone()
        }
    }
}
