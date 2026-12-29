//! A unit's own figures for its targets (docs/protocol.md, "Outcomes", "A unit's readings"). A figure is a unit's own
//! only when a plugin attached to that unit gave it: the org's numbers never stand in for it, and a target with no such
//! plugin says that nothing tells.
use crate::ids::Id;
use crate::observation::{Observation, Uncounted};
use crate::reading::AimReading;
use crate::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How many days of a unit's numbers, the node's today the last, `points` holds at most.
pub const UNIT_POINT_DAYS: i64 = 90;

/// Whether a target has a figure of its unit's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FigureState {
    /// No plugin attached to the unit gives the KPI its numbers, so nothing says what the unit's figure is.
    NotLinked,
    /// A plugin of the unit gives the KPI its numbers, and none has been entered yet.
    NoNumber,
    Known,
}

/// Where one target of a unit stands, by the unit's own numbers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct TargetReading {
    pub kpi: Id,
    pub figure: FigureState,
    /// With `known`: the first number the unit's plugin gave, and the latest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<Observation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest: Option<Observation>,
    /// The unit's numbers of the last `UNIT_POINT_DAYS` days, oldest first, one for each day.
    pub points: Vec<Observation>,
    /// The unit's plugin cannot give the number now: what is here was entered before.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub unread: bool,
    /// Why the unit's plugin has no number to give, when nothing failed. Never set together with `unread`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uncounted: Option<Uncounted>,
    /// The finished work of the unit's team and the teams below it that was aimed at this KPI, each read against the
    /// unit's numbers: with no number of the unit, its `before` and `after` are not there.
    pub work: Vec<AimReading>,
}

/// The targets of one unit, in the order of the definition.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UnitReading {
    pub unit: Id,
    pub targets: Vec<TargetReading>,
}

/// `GET /api/orgs/<org>/units/<unit>/readings`: the unit and each unit below it that has a target, in the order of the
/// definition. Owner-only, like every route of the numbers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UnitReadings {
    pub org: Id,
    pub generated_at: Timestamp,
    pub units: Vec<UnitReading>,
}
