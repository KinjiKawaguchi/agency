//! What a unit's key gives its holder and where it stops, as the history's fields. A term that the key does not have is
//! said as such (`KeyTerm::Without`) and never by leaving it out, so that a reader takes no missing part for "no limit".
use super::NamedId;
use crate::Id;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One term of a unit's key, a person's or an agent's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum KeyTerm {
    /// The account of the person who holds the key.
    Account(Id),
    /// The pairing code of the key: of a changed one, that of the key it has now.
    PairingCode(String),
    /// The most units below the unit that a version of a person's key may hold.
    MostUnits(u32),
    /// The most agents in the unit and below it that a version of a person's key may hold.
    MostAgents(u32),
    /// The unit whose key an agent's key is handed on from.
    Under(NamedId),
    /// What an agent's key may change.
    Reach(KeyReach),
    /// The external parties handed over to an agent's key: an empty list is none.
    Externals(Vec<NamedId>),
    /// The most that the weekly budgets of the units below may total, in whole US dollars.
    WeeklyBudgetsUsd(u32),
    /// When an agent's key ends (RFC 3339).
    Until(String),
    VersionsPerHour(u32),
    VersionsPerDay(u32),
    RemovalsPerVersion(u32),
    RemovalsPerHour(u32),
    /// The key does not have this bound.
    Without(KeyBound),
}

/// A bound that an agent's key may have or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum KeyBound {
    /// Another unit's key that it is handed on from.
    Under,
    /// An end.
    Until,
    VersionsPerHour,
    VersionsPerDay,
    RemovalsPerVersion,
    RemovalsPerHour,
}

/// The units and agents that an agent's key may change. With none of them it reaches nothing below its unit. A key
/// names at most 200 (`agent_unit_keys::MAX_REACH_IDS`), so none is left out here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KeyReach {
    /// Every unit and agent below its unit, those added later too.
    pub whole_subtree: bool,
    pub units: Vec<NamedId>,
    pub agents: Vec<NamedId>,
}
