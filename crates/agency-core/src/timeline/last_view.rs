//! What the node keeps of the view of each of its teams it read last, to give the team's timelines by while the team's
//! runtime does not answer (docs/protocol.md, "Timeline", "Who reads it"): the names that were agents, whom the team's
//! `people` mapped each to, and of which time the view is. In memory only, one view for each team, for `USED_FOR`.
//!
//! A timeline is kept under an agent's name, so a name that another agent took meanwhile is where an older view goes
//! wrong. The node can tell two signs of it without the runtime: `people` map the name to another id, and a session
//! the node had not heard of sends changes under it. With either, the older view says nothing of whose steps are kept.
use crate::agent_keys::may_act_as;
use crate::config::{HostedTeam, RuntimeCommand};
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::runtime::RuntimeError;
use agency_proto::timeline::VIEW_AGE_SECONDS;
use agency_proto::view::PersonKind;
use agency_proto::{Id, OrgDefinition, TeamView};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Mutex, MutexGuard};

/// How long after its time a view is still gone by.
pub(crate) const USED_FOR: Duration = Duration::seconds(VIEW_AGE_SECONDS);
/// How long after the log said that a team's timelines are given by an older view it does not say so again.
const SAID_AGAIN_AFTER: Duration = Duration::hours(1);

type Team = (Id, Id);

fn key(team: &HostedTeam) -> Team {
    (team.org.clone(), team.team.clone())
}

/// The names the view shows as an agent and as nothing else.
pub(super) fn agents_in(view: &TeamView) -> BTreeSet<&str> {
    let others: BTreeSet<&str> = view
        .people
        .iter()
        .filter(|one| one.kind != PersonKind::Agent)
        .map(|one| one.id.as_str())
        .collect();
    view.people
        .iter()
        .map(|one| one.id.as_str())
        .filter(|name| !others.contains(name))
        .collect()
}

/// What is kept of one view.
struct Seen {
    /// The runtime's own time for the view, which an adapter may give again for up to a minute, but no later than when
    /// the read of it began.
    at: OffsetDateTime,
    /// When the read of it began, which tells two reads of one view apart.
    began: OffsetDateTime,
    /// The runtime it was read from: that of a team hosted anew with another command has not been read.
    runtime: RuntimeCommand,
    /// Each name that was an agent, with whom `people` mapped it to.
    agents: BTreeMap<String, Option<Id>>,
}

impl Seen {
    fn of(team: &HostedTeam, began: OffsetDateTime, view: &TeamView) -> Option<Self> {
        let made = clock::parse(view.generated_at.as_str())?;
        Some(Self {
            at: made.min(began),
            began,
            runtime: team.runtime.clone(),
            agents: agents_in(view)
                .into_iter()
                .map(|name| (name.to_owned(), team.people.get(name).cloned()))
                .collect(),
        })
    }
}

/// An older view as an answer goes by it at `now`.
pub(crate) struct Older {
    pub at: OffsetDateTime,
    pub now: OffsetDateTime,
    agents: BTreeMap<String, Option<Id>>,
}

impl Older {
    /// The names a reader may be given by what the org's definition and the team's `people` say now.
    pub fn names(&self, definition: Option<&OrgDefinition>, hosted: &HostedTeam) -> BTreeSet<&str> {
        self.agents
            .keys()
            .map(String::as_str)
            .filter(|name| may_act_as(definition, hosted, name))
            .collect()
    }
}

#[derive(Default)]
struct State {
    /// The latest time this was asked or told anything at, by the node's clock.
    told: Option<OffsetDateTime>,
    seen: HashMap<Team, Seen>,
    /// When a session the node had not heard of last sent changes under a name, by team and name.
    begun: HashMap<(Team, String), OffsetDateTime>,
    /// When the log last said that a team's timelines are given by an older view.
    said: HashMap<Team, OffsetDateTime>,
}

impl State {
    /// Drops what is too old at `now`. A clock that went back can no longer tell how old a view is, so every view goes.
    fn pass(&mut self, now: OffsetDateTime) {
        if self.told.is_some_and(|told| now < told) {
            self.seen.clear();
        }
        self.told = Some(now);
        self.seen.retain(|_, seen| now - seen.at <= USED_FOR);
        self.begun.retain(|_, at| now - *at <= USED_FOR);
        self.said.retain(|_, at| now - *at < SAID_AGAIN_AFTER);
    }

    fn keep(&mut self, team: Team, seen: Seen) {
        let is_newer = self
            .seen
            .get(&team)
            .is_none_or(|kept| (seen.at, seen.began) >= (kept.at, kept.began));
        if is_newer {
            self.seen.insert(team, seen);
        }
    }

    /// Forgets the view of a runtime whose word since is something else than a view.
    fn forget(&mut self, team: &Team, began: OffsetDateTime) {
        if self.seen.get(team).is_some_and(|kept| kept.at <= began) {
            self.seen.remove(team);
        }
    }
}

/// The last view of each team. The time is read while the state is held, so that two callers never look like a clock
/// that goes back.
#[derive(Default)]
pub(crate) struct LastViews(Mutex<State>);

impl LastViews {
    fn state_at(
        &self,
        clock: impl FnOnce() -> OffsetDateTime,
    ) -> (MutexGuard<'_, State>, OffsetDateTime) {
        let mut state = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = clock();
        state.pass(now);
        (state, now)
    }

    /// Notes what a read of the view of `team`, begun at `began`, came to. Every read of a hosted team's view that says
    /// who its agents are is noted, so that what is kept is the newest the node has read.
    pub fn note(
        &self,
        team: &HostedTeam,
        began: OffsetDateTime,
        answer: &Result<TeamView, RuntimeError>,
        clock: impl FnOnce() -> OffsetDateTime,
    ) {
        let (mut state, now) = self.state_at(clock);
        match answer {
            Ok(view) => {
                // A read that ends before it began: the clock went back meanwhile.
                if let Some(seen) = Seen::of(team, began, view).filter(|_| began <= now) {
                    state.keep(key(team), seen);
                }
            }
            Err(error) if !error.is_unanswered() => state.forget(&key(team), began),
            Err(_) => {}
        }
    }

    /// Notes that a session the node had not heard of sends changes under `name`. Said before they are kept, so that who
    /// reads the changes and asks then (`unsure_of`) is told.
    pub fn note_session(
        &self,
        org: &Id,
        team: &Id,
        name: &str,
        clock: impl FnOnce() -> OffsetDateTime,
    ) {
        let (mut state, now) = self.state_at(clock);
        let team = (org.clone(), team.clone());
        // The later of the two after a clock that went back: the name stays unsure for longer, never for less.
        let latest = state.begun.entry((team, name.to_owned())).or_insert(now);
        *latest = (*latest).max(now);
    }

    /// The view of `team` read last, while it is not too old.
    pub fn older(
        &self,
        team: &HostedTeam,
        clock: impl FnOnce() -> OffsetDateTime,
    ) -> Option<Older> {
        let (state, now) = self.state_at(clock);
        let seen = state.seen.get(&key(team))?;
        (seen.runtime == team.runtime).then(|| Older {
            at: seen.at,
            now,
            agents: seen.agents.clone(),
        })
    }

    /// The names of `older`, a view of `team`, that another agent may have taken since: those that `people` map to
    /// another id now, and those under which a session began to send at the view's time or after.
    pub fn unsure_of(
        &self,
        older: &Older,
        team: &HostedTeam,
        clock: impl FnOnce() -> OffsetDateTime,
    ) -> BTreeSet<String> {
        let (state, _) = self.state_at(clock);
        let has_begun = |name: &String| {
            let begun = state.begun.get(&(key(team), name.clone()));
            begun.is_some_and(|at| *at >= older.at)
        };
        older
            .agents
            .iter()
            .filter(|(name, mapped)| mapped.as_ref() != team.people.get(*name) || has_begun(name))
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// Whether the log is to say now that the timelines of `team` are given by an older view: once an hour at most.
    pub fn is_to_say(&self, team: &HostedTeam, clock: impl FnOnce() -> OffsetDateTime) -> bool {
        let (mut state, now) = self.state_at(clock);
        let is_first = !state.said.contains_key(&key(team));
        if is_first {
            state.said.insert(key(team), now);
        }
        is_first
    }

    /// Forgets the views of the teams that are not among `served`.
    pub fn keep_only(&self, served: &[HostedTeam]) {
        let served: BTreeSet<Team> = served.iter().map(key).collect();
        let mut state = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.seen.retain(|team, _| served.contains(team));
    }
}

#[cfg(test)]
mod tests;
