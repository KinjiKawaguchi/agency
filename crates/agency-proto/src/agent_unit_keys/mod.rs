//! An agent-held delegation (agency#2024): the root hands a unit to an agent of it, whose key signs the versions that
//! change what is below the unit without the owner each time. What it may change is decided by the difference between
//! two versions (`check_agent_change`): a change is *marked* (visible and undoable), *arming* (it gives a key or a node
//! something it did not have, so only the owner's version carries it), or refused. docs/protocol.md, "An agent-held
//! delegation", is the specification.
mod change;
pub(crate) mod labels;
pub(crate) mod placement;
mod practices;
mod restore;
mod seats;
mod terms;
mod validate;

use crate::clock;
use crate::ids::Id;
use crate::keys::PublicKey;
use crate::org::{OrgDefinition, SignedOrg};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use change::{
    added_agents, added_units, budget_limit, budget_total, check_agent_change, editable_ids,
    unit_in_reach, Arming, Verdict,
};
#[cfg(kani)]
pub(crate) use placement::is_outside_the_org;
pub use restore::taken_back;
pub use terms::DelegationTerms;
pub(crate) use validate::validate;

/// The most ids in the reach of one delegation (`units`, `agents` and `externals` together).
pub const MAX_REACH_IDS: usize = 200;
/// The most units, agents and external parties one holder adds in all.
pub const MAX_ADDED_UNITS: usize = 50;
pub const MAX_ADDED_AGENTS: usize = 200;
pub const MAX_ADDED_EXTERNALS: usize = 20;
/// The most agent ids a definition keeps as retired.
pub const MAX_RETIRED_AGENTS: usize = 500;
/// The most characters of a note a version carries.
pub const MAX_NOTE_CHARS: usize = 200;
/// How deep delegations hand a sub-unit on.
pub const MAX_DEPTH: usize = 4;
/// The limits a node that does not list `agentUnitLimitsOptional` takes, and only these: each limit set, versions an
/// hour and a day at most these, removals in a version and in an hour at most these. A delegation past them is written
/// only once every node of the org lists the capability.
pub const BOUNDED_PER_HOUR: u32 = 30;
pub const BOUNDED_PER_DAY: u32 = 200;
pub const BOUNDED_REMOVALS_PER_VERSION: u32 = 50;
pub const BOUNDED_REMOVALS_PER_HOUR: u32 = 100;
/// The words an agent's label never passes for.
pub const RESERVED_WORDS: [&str; 6] = ["owner", "root", "admin", "security", "support", "system"];

/// A unit whose changes below it an agent signs with a key of its own, and how far its reach goes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, optional_fields)]
#[non_exhaustive]
pub struct AgentDelegation {
    pub unit: Id,
    /// The agent of the org, in the unit's subtree, that holds the key.
    pub agent: Id,
    pub public_key: PublicKey,
    /// The unit of the delegation this one is handed on from. Left out for a delegation the root made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub under: Option<Id>,
    /// Whether the reach is the whole subtree, read from each version as it is: every unit below `unit` and every
    /// agent in `unit` or below it, the ones added or moved in later too. `units` and `agents` are then empty, and
    /// `externals` still names the external parties handed over. Left out when false: the reach is the listed ids.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, type = "boolean")]
    pub whole_subtree: bool,
    /// The units of the subtree in reach, when the reach is not the whole subtree: the ids the delegation names. What
    /// the holder adds is in reach too (`addedBy`).
    #[serde(default)]
    pub units: Vec<Id>,
    /// The agents in reach.
    #[serde(default)]
    pub agents: Vec<Id>,
    /// The external parties the owner hands over.
    #[serde(default)]
    pub externals: Vec<Id>,
    /// When the delegation ends (RFC 3339), if the one who delegates sets an end: left out, the delegation has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    /// The most the weekly budgets of the subtree may total after a version of this key, in whole US dollars.
    pub weekly_budget_ceiling_usd: u32,
    /// The most versions of this key the root's node marks in an hour, and in a day. Left out, there is no limit: the
    /// one who delegates sets a limit or none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_hour: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_day: Option<u32>,
    /// The most removals in one version of this key, and in an hour of its versions, past which the root's node holds
    /// the version for the owner. Left out, removals are never held for their number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removals_per_version: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removals_per_hour: Option<u32>,
}

impl AgentDelegation {
    /// A delegation of `unit` to `agent`, with an empty reach, no end, no budget to raise and no limits on counts.
    /// Built through this and its `with_` methods, never by a struct literal.
    pub fn new(unit: Id, agent: Id, public_key: PublicKey) -> Self {
        Self {
            unit,
            agent,
            public_key,
            under: None,
            whole_subtree: false,
            units: vec![],
            agents: vec![],
            externals: vec![],
            until: None,
            weekly_budget_ceiling_usd: 0,
            per_hour: None,
            per_day: None,
            removals_per_version: None,
            removals_per_hour: None,
        }
    }

    /// The same delegation, ending at `until` (RFC 3339), or with no end.
    #[must_use]
    pub fn with_until(self, until: Option<String>) -> Self {
        Self { until, ..self }
    }

    /// The same delegation, handed on from the delegation of `under`.
    #[must_use]
    pub fn with_under(self, under: Option<Id>) -> Self {
        Self { under, ..self }
    }

    /// The same delegation with this reach: these ids, not the whole subtree.
    #[must_use]
    pub fn with_reach(self, units: Vec<Id>, agents: Vec<Id>, externals: Vec<Id>) -> Self {
        Self {
            whole_subtree: false,
            units,
            agents,
            externals,
            ..self
        }
    }

    /// The same delegation reaching the whole subtree, as it is in each version, and these external parties.
    #[must_use]
    pub fn with_whole_subtree(self, externals: Vec<Id>) -> Self {
        Self {
            whole_subtree: true,
            units: vec![],
            agents: vec![],
            externals,
            ..self
        }
    }

    #[must_use]
    pub fn with_ceiling(self, weekly_budget_ceiling_usd: u32) -> Self {
        Self {
            weekly_budget_ceiling_usd,
            ..self
        }
    }

    /// The same delegation with all four limits set: versions an hour and a day, removals in a version and in an hour.
    #[must_use]
    pub fn with_limits(
        self,
        per_hour: u32,
        per_day: u32,
        removals_per_version: u32,
        removals_per_hour: u32,
    ) -> Self {
        self.with_optional_limits(
            Some(per_hour),
            Some(per_day),
            Some(removals_per_version),
            Some(removals_per_hour),
        )
    }

    /// The same delegation with these limits, each one set or left out (no limit).
    #[must_use]
    pub fn with_optional_limits(
        self,
        per_hour: Option<u32>,
        per_day: Option<u32>,
        removals_per_version: Option<u32>,
        removals_per_hour: Option<u32>,
    ) -> Self {
        Self {
            per_hour,
            per_day,
            removals_per_version,
            removals_per_hour,
            ..self
        }
    }

    /// Whether a node that does not list `agentUnitLimitsOptional` takes these limits: each set, and within the
    /// `BOUNDED_` values.
    pub fn has_bounded_limits(&self) -> bool {
        let within = |limit: Option<u32>, bound: u32| limit.is_some_and(|one| one <= bound);
        within(self.per_hour, BOUNDED_PER_HOUR)
            && within(self.per_day, BOUNDED_PER_DAY)
            && within(self.removals_per_version, BOUNDED_REMOVALS_PER_VERSION)
            && within(self.removals_per_hour, BOUNDED_REMOVALS_PER_HOUR)
    }
}

/// `after` with what it removes from `before` (units, agents, external parties) taken out of the lists of every agent
/// delegation: a version that removes what a list names takes it out of the list in the same step, so that removing
/// it needs no new delegation first, and an id added again later is not in the reach for having been named once. An
/// id `before` did not have is left in the list, for the definition's rules to refuse.
pub fn without_removed(before: &OrgDefinition, after: OrgDefinition) -> OrgDefinition {
    let gone = change::removed(before, &after);
    let mut kept = after;
    kept.root.agent_delegations = kept
        .root
        .agent_delegations
        .iter()
        .map(|one| change::without(one, &gone))
        .collect();
    kept
}

/// Whether `note` may ride on a version: printable, one line, 1 to `MAX_NOTE_CHARS` characters.
pub fn note_ok(note: &str) -> bool {
    (1..=MAX_NOTE_CHARS).contains(&note.chars().count())
        && !note
            .chars()
            .any(|c| c.is_control() || crate::org::is_hidden_char(c))
}

/// Every rule a version signed by an agent's unit key meets after `current`, but the mark: what the root's node checks
/// before it marks or holds one, and what every node checks before it takes one. Answers the unit and what the change
/// is (`Verdict`).
pub fn verdict(current: &SignedOrg, next: &SignedOrg) -> Result<(Id, Verdict), String> {
    let now = &current.body;
    let unit = next.unit.clone().ok_or("no unit")?;
    if now.root.pending.is_some() {
        return Err("no version signed by a unit's key is taken while a recovery waits".into());
    }
    let delegation =
        delegation_of(now, &unit).ok_or_else(|| format!("unit {unit} is not delegated"))?;
    if next.signer != delegation.agent || !next.verify_agent_unit(&delegation.public_key) {
        return Err(format!("not signed by the key of unit {unit}"));
    }
    if next.note.as_deref().is_some_and(|note| !note_ok(note)) {
        return Err("a note is printable, on one line, and at most 200 characters".into());
    }
    check_term(now, delegation, clock::parse(&next.body.at))?;
    let verdict = check_agent_change(now, &next.body, delegation)?;
    Ok((unit, verdict))
}

/// A version signed exactly at a delegation's end is still in time.
pub fn check_term(
    now: &OrgDefinition,
    delegation: &AgentDelegation,
    at: Option<clock::OffsetDateTime>,
) -> Result<(), String> {
    let mut current_delegation = Some(delegation);
    while let Some(one) = current_delegation {
        let is_before_the_end = match one.until.as_deref().map(clock::parse) {
            None => true,
            Some(until) => matches!((at, until), (Some(at), Some(until)) if at <= until),
        };
        if !is_before_the_end {
            return Err(format!(
                "the delegation of unit {} ended before this version",
                one.unit
            ));
        }
        current_delegation = one
            .under
            .as_ref()
            .and_then(|above| delegation_of(now, above));
    }
    Ok(())
}

/// The same as `verdict`, for a version that is taken as it is: one that is arming is refused here, since only the
/// owner's version carries an arming change.
pub fn check_unmarked(current: &SignedOrg, next: &SignedOrg) -> Result<Id, String> {
    let (unit, verdict) = verdict(current, next)?;
    if let Some(arming) = verdict.arming.first() {
        return Err(format!(
            "a version of an agent's key never does this: {arming}"
        ));
    }
    Ok(unit)
}

/// The agent-held delegation of `unit` in `definition`.
pub fn delegation_of<'a>(definition: &'a OrgDefinition, unit: &Id) -> Option<&'a AgentDelegation> {
    definition
        .root
        .agent_delegations
        .iter()
        .find(|one| &one.unit == unit)
}
