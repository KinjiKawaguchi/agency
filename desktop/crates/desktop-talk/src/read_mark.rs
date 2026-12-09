use crate::Place;
use desktop_client::{Error, talk::ReadMarkAnswer};
use std::collections::{HashMap, HashSet};

/// What the node answered to a read mark.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// It moved the mark and gave the count.
    Marked,
    /// The node refuses the account's read marks (403): no more are sent, and no count is drawn that it did not give.
    Refused,
    /// The account holds no such conversation (404): no more marks of that conversation until it is opened again, and
    /// no other conversation is touched.
    NotHeld,
    /// Any other failure: silent. The entry stays as sent: it is tried again only for a newer entry, or once the
    /// conversation is opened again (`reopened`), never at the next start, so a node that always fails is asked once
    /// for each entry and each opening.
    Failed,
}

/// What the node's answer to a read mark is to the marks: only a 403 ends them all (the account is not the owner), a 404
/// ends the one conversation's, and everything else, a sign-in that is gone (401) included, is a failure that changes
/// nothing here; the sign-in flow is the page's to start, not this state's. An error that is not an answer is a failure.
pub fn mark_outcome(answer: &Result<ReadMarkAnswer, Error>) -> Outcome {
    match answer {
        Ok(ReadMarkAnswer::Marked { .. }) => Outcome::Marked,
        Ok(ReadMarkAnswer::Refused) => Outcome::Refused,
        Ok(ReadMarkAnswer::NotHeld) => Outcome::NotHeld,
        Ok(ReadMarkAnswer::SignInGone | ReadMarkAnswer::Failed) | Err(_) => Outcome::Failed,
    }
}

/// When the account's read mark of a conversation moves: to its newest entry, once that entry has been on the screen,
/// and once for each newest entry. The mark is the account's and the node keeps it for every client, so this keeps
/// nothing of its own but what it has sent. Keep one for each account; a switch of account starts a new one.
#[derive(Clone, Debug, Default)]
pub struct ReadMarks {
    sent: HashMap<Place, String>,
    /// The conversations the node says the account does not hold: none of their entries is sent.
    not_held: HashSet<Place>,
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
            && !self.not_held.contains(place)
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
                not_held: self.not_held.clone(),
                is_refused: false,
            },
            newest.to_owned(),
        ))
    }

    /// What became of the send of `newest` for `place`. A failure changes nothing: the entry stays as sent. A refusal ends
    /// every conversation's marks; a conversation the node does not hold ends its own only.
    pub fn settled(&self, place: &Place, outcome: Outcome) -> Self {
        let mut not_held = self.not_held.clone();
        if outcome == Outcome::NotHeld {
            not_held.insert(place.clone());
        }
        Self {
            not_held,
            is_refused: self.is_refused || outcome == Outcome::Refused,
            ..self.clone()
        }
    }

    /// The conversation is opened again: its newest entry is sent once more, whatever became of it before (one request
    /// for each opening, which the node answers with the same count).
    pub fn reopened(&self, place: &Place) -> Self {
        let mut sent = self.sent.clone();
        sent.remove(place);
        let mut not_held = self.not_held.clone();
        not_held.remove(place);
        Self {
            sent,
            not_held,
            ..self.clone()
        }
    }
}
