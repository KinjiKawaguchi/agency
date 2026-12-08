//! What the inbox list shows for each read state. A count is shown only from one complete read that nothing
//! has failed since; a failed read is told in the app's own words, never with the node's text. A read that missed
//! a team shows the teams read, with the failure above them and no count.
use crate::{Inbox, InboxData, ReadStatus, Row};
use desktop_client::Error;

/// The kind of node answer a failed read is told as.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    /// No connection, or no answer in time.
    Unreachable,
    /// The node answered and refused the read, including an app it does not admit.
    Refused,
    /// Anything else: an answer that cannot be read or is too large, a redirect or a sign-in the node did not take (the
    /// app starts the sign-in again, and no word says "refused" of it), a node error.
    Other,
    /// The app or the node is too old: the startup notice says so, not the list.
    UpdateApp,
    UpdateNode,
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        match error {
            Error::Transport => Self::Unreachable,
            Error::NotAdmitted => Self::Refused,
            Error::Rejected(status) if (400..500).contains(&status) => Self::Refused,
            Error::UpdateApp => Self::UpdateApp,
            Error::UpdateNode => Self::UpdateNode,
            Error::Rejected(_)
            | Error::Redirect
            | Error::SignInNotTaken
            | Error::WrongAccount
            | Error::InvalidResponse
            | Error::ResponseTooLarge
            | Error::InvalidPath
            | Error::InvalidRequest
            | Error::InvalidAddress
            | Error::InvalidIdentity => Self::Other,
        }
    }
}

/// The heading's numbers: the viewer's open requests and the people waiting on them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Summary {
    pub requests: usize,
    pub waiting: usize,
}

/// Said where a complete read shows no row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Nothing {
    /// The read has no request at all.
    Empty,
    /// Conditions hide every request; offered with a way to remove them.
    NoMatch,
}

#[derive(Clone, Debug)]
pub enum List<'a> {
    /// No complete read yet and none failed: the list's shape, no numbers.
    Loading,
    /// No complete read, and the last one failed: the failure and "Read again", no numbers.
    Unreadable(Failure),
    /// The rows of the last complete read.
    Read {
        rows: Vec<&'a Row>,
        /// The read after it failed: told above the rows, with "Read again".
        failure: Option<Failure>,
        /// A read after it is under way: the rows stay, with a quiet loading line after them.
        rereading: bool,
        /// None while a failure is told, and while a team failed.
        summary: Option<Summary>,
        /// Whether every team was read, so that a group's count counts all of it: false while a team failed.
        counted: bool,
        /// None while a failure is told or a read is under way.
        nothing: Option<Nothing>,
    },
}

impl Inbox {
    pub fn list(&self) -> List<'_> {
        let failure = match self.status() {
            ReadStatus::Failed(error) => Some(Failure::from(error)),
            ReadStatus::Ready => self
                .data()
                .and_then(InboxData::team_failure)
                .map(Failure::from),
            _ => None,
        };
        let (Some(data), Some(rows)) = (self.data(), self.visible()) else {
            return failure.map_or(List::Loading, List::Unreadable);
        };
        let rereading = self.status() == ReadStatus::Loading;
        let counted = data.is_complete();
        let summary = (failure.is_none() && counted).then(|| Summary {
            requests: data.rows().len(),
            waiting: data.waiting_people(),
        });
        let settled = failure.is_none() && !rereading && rows.is_empty();
        let nothing = settled.then(|| {
            if self.filters().count() > 0 {
                Nothing::NoMatch
            } else {
                Nothing::Empty
            }
        });
        List::Read {
            rows,
            failure,
            rereading,
            summary,
            counted,
            nothing,
        }
    }
}
