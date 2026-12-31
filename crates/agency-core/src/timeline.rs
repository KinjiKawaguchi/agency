//! An agent's timeline (docs/protocol.md, "Timeline"): the changes a node takes, how it folds them, and what it
//! gives a reader. Time comes from the caller.
mod fold;
pub mod intake;
pub(crate) mod last_view;
mod limits;
mod link;
mod read;
pub mod serve;
mod state;
mod tree;

use agency_proto::clock::OffsetDateTime;
use agency_proto::timeline::{AgentTimeline, TimelineBatch, TimelineChange, TimelineOp};
use state::{millis, Held, Millis, AHEAD, DAY, UNHEARD};

pub use state::TimelineRecord;

impl TimelineRecord {
    /// The record after a batch that passed `TimelineBatch::check`. Each change is taken on its own: one that
    /// cannot be read or breaks a rule is left out, and a text that `looks_secret` is left out of its change.
    pub fn receive(
        mut self,
        batch: &TimelineBatch,
        now: OffsetDateTime,
        looks_secret: impl Fn(&str) -> bool,
    ) -> Self {
        let now = millis(now);
        self.heard = now;
        for change in batch.read().flatten() {
            if let Ok(change) = change.taken(&looks_secret) {
                self.hold(&batch.session, change, now);
            }
        }
        limits::compact(self, now)
    }

    /// The record without what is no longer kept at `now`.
    pub fn compact(self, now: OffsetDateTime) -> Self {
        limits::compact(self, millis(now))
    }

    /// The agent's timeline as a reader is given it at `now`.
    pub fn timeline(&self, name: &str, now: OffsetDateTime) -> AgentTimeline {
        let now = millis(now);
        read::timeline(self, name, now, now - state::DAY)
    }

    /// The same, with nothing that ended before `since`: what an answer holds when a whole day is too long for it.
    pub fn timeline_since(
        &self,
        name: &str,
        now: OffsetDateTime,
        since: OffsetDateTime,
    ) -> AgentTimeline {
        read::timeline(self, name, millis(now), millis(since))
    }

    /// Whether the node keeps something of the agent's session `session`.
    pub(crate) fn has_session(&self, session: &str) -> bool {
        self.sessions.contains_key(session)
    }

    pub fn is_empty(&self) -> bool {
        self.sessions.is_empty()
    }

    /// Whether nothing is left to keep: no change, step or run, no id of a step that left that is still
    /// remembered, and nothing heard of for a day.
    pub fn holds_nothing(&self, now: OffsetDateTime) -> bool {
        let now = millis(now);
        self.sessions.values().all(|session| {
            session.pending.is_empty()
                && session.kept.steps.is_empty()
                && session.kept.runs.is_empty()
                && !session.remembers(now)
                && session.shown_last.is_none_or(|at| at < now - DAY)
        })
    }

    /// Whether no batch has come for so long that the record goes, whatever it holds.
    pub fn is_abandoned(&self, now: OffsetDateTime) -> bool {
        millis(now) - self.heard >= UNHEARD
    }

    fn hold(&mut self, session: &str, change: TimelineChange, now: Millis) {
        let is_too_far = i128::from(change.seq) > i128::from(now) + i128::from(DAY);
        if change.op == TimelineOp::Unknown || is_too_far {
            return;
        }
        let session = self.sessions.entry(session.into()).or_default();
        if session
            .folded_seq
            .is_some_and(|folded| change.seq <= folded)
            || session.pending.contains_key(&change.seq)
        {
            return;
        }
        let sent = agency_proto::clock::parse(change.at.as_str()).map_or(now, millis);
        let is_old = sent < now - DAY;
        let at = if is_old || sent > now + AHEAD {
            now
        } else {
            sent
        };
        if fold::shows_work(&change.op) && !is_old {
            session.shown_first = Some(session.shown_first.map_or(at, |first| first.min(at)));
            session.shown_last = Some(session.shown_last.map_or(at, |last| last.max(at)));
        }
        session.pending.insert(
            change.seq,
            Held {
                at,
                is_old,
                is_withheld: change.is_withheld,
                change: change.op,
            },
        );
    }
}

#[cfg(test)]
mod tests;
