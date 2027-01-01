//! Which other nodes give no answer, from every call this node makes of them (`heard_peers`). Kept in memory only: what
//! came before this node started is not known, so a silence begins anew with the first try after the start.
use crate::ports::Sign;
use agency_proto::client::home_node_origin;
use agency_proto::clock::OffsetDateTime;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// One call to another node.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Try {
    pub asked_at: OffsetDateTime,
    /// The other node answers it from what it keeps, and waits for no team's runtime: only such a call that gets no
    /// answer shows that the node itself is silent.
    pub is_from_the_node_alone: bool,
}

#[derive(Default)]
pub(crate) struct Heard {
    origins: Mutex<HashMap<String, Origin>>,
}

#[derive(Default)]
struct Origin {
    answered_at: Option<OffsetDateTime>,
    silence: Option<Silence>,
}

/// The tries since the last answer, none of which got any.
struct Silence {
    since: OffsetDateTime,
    /// When the first of those that the node answers alone was given up.
    given_up_at: Option<OffsetDateTime>,
    /// Another of them was made after that: a pause of one try is no silence.
    is_sure: bool,
}

impl Heard {
    /// Notes what came of `tried`, which ended at `now`.
    pub(crate) fn note(&self, origin: &str, tried: Try, sign: Sign, now: OffsetDateTime) {
        if sign == Sign::Nothing {
            return;
        }
        let mut origins = self.origins();
        let of_it = origins.entry(key(origin)).or_default();
        if sign == Sign::Answered {
            *of_it = Origin {
                answered_at: Some(now),
                silence: None,
            };
            return;
        }
        // The node answered something else while this try waited.
        if of_it.answered_at.is_some_and(|at| at >= tried.asked_at) {
            return;
        }
        of_it.silence = Some(longer(of_it.silence.take(), tried, now));
    }

    /// Since when the node at `origin` gives no answer: the first try since its last answer. `None` unless that is sure.
    pub(super) fn silent_since(&self, origin: &str) -> Option<OffsetDateTime> {
        let origins = self.origins();
        let silence = origins.get(&key(origin))?.silence.as_ref()?;
        silence.is_sure.then_some(silence.since)
    }

    /// Forgets every node but `origins`: calls go to others too, and the memory is not to grow with them.
    pub(crate) fn keep_only(&self, origins: impl Iterator<Item = String>) {
        let kept: HashSet<String> = origins.map(|origin| key(&origin)).collect();
        self.origins().retain(|origin, _| kept.contains(origin));
    }

    fn origins(&self) -> MutexGuard<'_, HashMap<String, Origin>> {
        self.origins.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The silence with one more try that got no answer.
fn longer(before: Option<Silence>, tried: Try, now: OffsetDateTime) -> Silence {
    let since = before
        .as_ref()
        .map_or(tried.asked_at, |one| one.since.min(tried.asked_at));
    let given_up_at = before.as_ref().and_then(|one| one.given_up_at);
    let was_sure = before.is_some_and(|one| one.is_sure);
    if !tried.is_from_the_node_alone {
        return Silence {
            since,
            given_up_at,
            is_sure: was_sure,
        };
    }
    Silence {
        since,
        given_up_at: given_up_at.or(Some(now)),
        is_sure: was_sure || given_up_at.is_some_and(|at| tried.asked_at > at),
    }
}

fn key(origin: &str) -> String {
    home_node_origin(origin).unwrap_or_else(|| origin.to_owned())
}
