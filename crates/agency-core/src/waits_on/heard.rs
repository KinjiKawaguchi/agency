//! When each other node last gave this node any answer. Kept in memory only: of the time before this node started it
//! knows nothing, so a silence that began earlier is told only once a read after the start got no answer either.
use crate::ports::{PeerError, Sign};
use agency_proto::client::home_node_origin;
use agency_proto::clock::OffsetDateTime;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

pub(crate) struct Heard {
    started_at: OffsetDateTime,
    answers: Mutex<HashMap<String, OffsetDateTime>>,
}

impl Heard {
    pub(crate) fn new(started_at: OffsetDateTime) -> Self {
        Self {
            started_at,
            answers: Mutex::default(),
        }
    }

    /// Notes what came of a request to `origin`: an error is an answer too.
    pub(crate) fn note<T>(&self, origin: &str, given: &Result<T, PeerError>, now: OffsetDateTime) {
        let has_answered = match given {
            Ok(_) => true,
            Err(error) => error.sign() == Sign::Answered,
        };
        if has_answered {
            self.answers().insert(key(origin), now);
        }
    }

    /// The latest time at which the node at `origin` may have answered this node.
    pub(super) fn last(&self, origin: &str) -> OffsetDateTime {
        let answered = self.answers().get(&key(origin)).copied();
        answered.unwrap_or(self.started_at)
    }

    fn answers(&self) -> MutexGuard<'_, HashMap<String, OffsetDateTime>> {
        self.answers.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn key(origin: &str) -> String {
    home_node_origin(origin).unwrap_or_else(|| origin.to_owned())
}
