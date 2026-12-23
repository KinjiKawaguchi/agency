//! What the node keeps of each team runtime's `describe`, and when it asks again (agency#2368). The runtime and the
//! node are started and changed apart: an operator may turn on a setting that makes the runtime list more ops while the
//! node runs. So a kept description is used for `kept_for`, and a call that wants an op it does not list asks again
//! once it is `lacking_after` old. Whoever decides to ask stamps the time first, under the lock, so that the calls that
//! come meanwhile use what is kept: a runtime that truly lacks an op is described at most once in each `lacking_after`,
//! however often the op is asked for, and whether or not the describe answers. Before any description of a team is
//! kept, there is nothing to use, so each call describes until one answers.
use super::{call, request, unavailable, Inner, RUNTIME_VERSION};
use agency_core::config::HostedTeam;
use agency_proto::runtime::{Describe, RuntimeError};
use agency_proto::Id;
use agency_proto::RuntimeCall;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// When a team runtime is described again (`DescribeAgain::default` unless set).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DescribeAgain {
    /// How long a description is used before the next call asks again.
    pub kept_for: Duration,
    /// How old a description must be before a call that wants an op it does not list asks again.
    pub lacking_after: Duration,
}

impl Default for DescribeAgain {
    fn default() -> Self {
        Self {
            kept_for: Duration::from_secs(300),
            lacking_after: Duration::from_secs(30),
        }
    }
}

/// Whether a call describes the team before it runs: when nothing is kept, when what is kept is `kept_for` old, or when
/// the call wants an op that what is kept does not list and it is `lacking_after` old. `asked_at` is when the kept
/// description was last asked for, answered or not.
pub(super) fn is_to_describe(
    asked_at: Option<Instant>,
    is_lacking: bool,
    now: Instant,
    again: DescribeAgain,
) -> bool {
    let Some(asked_at) = asked_at else {
        return true;
    };
    let age = now.saturating_duration_since(asked_at);
    age >= again.kept_for || (is_lacking && age >= again.lacking_after)
}

struct Kept {
    description: Describe,
    asked_at: Instant,
}

/// What a call is to do: use the kept description, or describe the team, with what was kept to fall back on if the
/// describe does not answer.
pub(super) enum Next {
    Use(Describe),
    Describe { kept: Option<Describe> },
}

/// The kept descriptions, by org and team.
#[derive(Default)]
pub(super) struct Descriptions {
    kept: Mutex<HashMap<(Id, Id), Kept>>,
    pub(super) again: DescribeAgain,
}

impl Descriptions {
    /// What a call that wants what `wants` says does next. When it describes, the time is stamped now, so that the
    /// calls that come before its answer use what is kept.
    pub(super) fn next(
        &self,
        key: &(Id, Id),
        wants: impl Fn(&Describe) -> bool,
        now: Instant,
    ) -> Option<Next> {
        let mut kept = self.kept.lock().ok()?;
        let Some(one) = kept.get_mut(key) else {
            return Some(Next::Describe { kept: None });
        };
        let is_lacking = !wants(&one.description);
        if !is_to_describe(Some(one.asked_at), is_lacking, now, self.again) {
            return Some(Next::Use(one.description.clone()));
        }
        one.asked_at = now;
        Some(Next::Describe {
            kept: Some(one.description.clone()),
        })
    }

    /// Keeps `description`, asked for at `asked_at`.
    pub(super) fn keep(
        &self,
        key: (Id, Id),
        description: Describe,
        asked_at: Instant,
    ) -> Option<()> {
        let kept = Kept {
            description,
            asked_at,
        };
        self.kept.lock().ok()?.insert(key, kept);
        Some(())
    }

    /// Forgets what is kept of a team: its runtime no longer speaks the version the node does.
    pub(super) fn forget(&self, key: &(Id, Id)) -> Option<()> {
        self.kept.lock().ok()?.remove(key);
        Some(())
    }
}

impl Inner {
    /// The node's prover for a call to a runtime that described itself as `described`: only when the runtime asks for the
    /// proof, and the node has a key to make it with.
    pub(super) fn prover_for(&self, described: &Describe) -> Option<&super::NodeProver> {
        self.prover
            .as_ref()
            .filter(|_| described.has_feature(agency_proto::runtime_proof::NODE_PROOF_FEATURE))
    }

    /// Whether the team's runtime lists `op`, describing it again first when what is kept does not and is old enough.
    pub(super) async fn lists_op(&self, team: &HostedTeam, op: &str) -> Result<bool, RuntimeError> {
        Ok(self.described(team, listing(op)).await?.supports(op))
    }

    /// `ensure_described`, noting a failure of it: that ran the team's command. An answer is not noted, since
    /// it says nothing of the call that follows.
    pub(super) async fn described(
        &self,
        team: &HostedTeam,
        wants: impl Fn(&Describe) -> bool,
    ) -> Result<Describe, RuntimeError> {
        let result = self.ensure_described(team, wants).await;
        if result.is_err() {
            self.observe(team, &result);
        }
        result
    }

    /// The team's description, for a call that wants what `wants` says: the kept one, or a new one when it is to be
    /// asked again (`described::is_to_describe`). A runtime that does not speak agency-runtime/1 is refused. A describe
    /// asked again that does not answer leaves the kept description in use until it is next to be asked.
    pub(super) async fn ensure_described(
        &self,
        team: &HostedTeam,
        wants: impl Fn(&Describe) -> bool,
    ) -> Result<Describe, RuntimeError> {
        let key = (team.org.clone(), team.team.clone());
        let poisoned = || unavailable("runtime state is poisoned");
        let now = Instant::now();
        let kept = match self.described.next(&key, wants, now).ok_or_else(poisoned)? {
            Next::Use(description) => return Ok(description),
            Next::Describe { kept } => kept,
        };
        let answer = call::<Describe>(&team.runtime, &request(team, RuntimeCall::Describe)).await;
        match (answer, kept) {
            (Ok(description), _) => self.kept_answer(team, key, description, now),
            (Err(_), Some(kept)) => Ok(kept),
            (Err(error), None) => Err(error),
        }
    }

    /// The team described now, never from what is kept (agency#3449): what a call that sends a `writeId` again is
    /// decided by. What it answers is kept for the calls that follow; a describe that fails answers its failure, never
    /// the kept description.
    pub(super) async fn described_now(&self, team: &HostedTeam) -> Result<Describe, RuntimeError> {
        let key = (team.org.clone(), team.team.clone());
        let now = Instant::now();
        let description =
            call::<Describe>(&team.runtime, &request(team, RuntimeCall::Describe)).await;
        let result = match description {
            Ok(description) => self.kept_answer(team, key, description, now),
            Err(error) => Err(error),
        };
        if result.is_err() {
            self.observe(team, &result);
        }
        result
    }

    /// A description the runtime answered, asked for at `asked_at`: noted, and kept when the runtime speaks the node's
    /// version; one that does not is forgotten and refused.
    fn kept_answer(
        &self,
        team: &HostedTeam,
        key: (Id, Id),
        description: Describe,
        asked_at: Instant,
    ) -> Result<Describe, RuntimeError> {
        let poisoned = || unavailable("runtime state is poisoned");
        if let Some(releases) = &self.releases {
            releases.note(&team.org, &team.team, &description);
        }
        if !description.speaks(RUNTIME_VERSION) {
            self.described.forget(&key).ok_or_else(poisoned)?;
            return Err(unavailable(format!(
                "the team runtime does not speak {RUNTIME_VERSION}"
            )));
        }
        self.described
            .keep(key, description.clone(), asked_at)
            .ok_or_else(poisoned)?;
        Ok(description)
    }
}

/// For a call of `op`: whether a description lists it.
pub(super) fn listing(op: &str) -> impl Fn(&Describe) -> bool + '_ {
    move |description| description.supports(op)
}

#[cfg(test)]
#[path = "described_properties.rs"]
mod properties;
