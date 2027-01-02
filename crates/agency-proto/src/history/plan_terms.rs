//! What a team's plan, a unit's targets and a team's participants say, as the values of a change (`ChangeOutcome`).
use super::{ChangeSubject, NamedId};
use crate::org::printable;
use crate::target::Target;
use crate::Id;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A project a team's plan pairs with a KPI.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EpicAim {
    /// The epic's item reference, made printable.
    pub epic: String,
    pub kpi: NamedId,
}

impl EpicAim {
    pub fn new(epic: &str, kpi: NamedId) -> Self {
        Self {
            epic: printable(epic),
            kpi,
        }
    }
}

/// The number a unit means to reach for a KPI, in the KPI's own unit, and the day it means to reach it by.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KpiTarget {
    pub kpi: NamedId,
    pub value: String,
    /// A day, as `YYYY-MM-DD`.
    pub by: String,
}

impl KpiTarget {
    pub fn new(kpi: NamedId, target: &Target) -> Self {
        Self {
            kpi,
            value: target.value.as_str().to_owned(),
            by: target.by.as_str().to_owned(),
        }
    }
}

/// A participant of a team, by the name its harness knows it by, and whom the org knows it as.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Participant {
    pub participant: Id,
    /// What it is in the org: an agent, a member, a seat or an external party. Left out where the org has none or more
    /// than one of its id, as of a seat somebody took.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kind: Option<ChangeSubject>,
    pub known_as: NamedId,
}

impl Participant {
    pub fn new(participant: Id, kind: Option<ChangeSubject>, known_as: NamedId) -> Self {
        Self {
            participant,
            kind,
            known_as,
        }
    }
}
