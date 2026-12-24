//! What the plugin "node numbers" is given of the node ("Node numbers" of "The plugins built into the node" in
//! docs/protocol.md): numbers that are the node's as a whole and no unit's. The port reads nothing of any unit: no
//! team, no delivery, no request.
use super::UnitUnknown;
use agency_proto::{Date, Id};
use async_trait::async_trait;

/// The share of the weekly usage limit that was used when a finished day ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LimitDay {
    pub date: Date,
    pub percent: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WeeklyLimit {
    /// The finished days the node holds a reading of, oldest first; none when it holds none.
    Read(Vec<LimitDay>),
    /// The unit has a unit above it, where a number of the whole node says nothing.
    NotTheTopUnit,
}

/// A day on which releases of Agency arrived at the owner's nodes, and the median of the seconds each took from its
/// publication.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArrivalDay {
    pub date: Date,
    pub seconds: u64,
    pub releases: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReleaseArrivals {
    /// The finished days releases arrived on, oldest first; none when none is known to have.
    Read(Vec<ArrivalDay>),
    /// As `Read`, while a node of the owner has not been read for a whole day, or ever: later days are held back.
    Held(Vec<ArrivalDay>),
    /// What it takes to tell could not be read: GitHub's releases, or what the node keeps.
    NotRead,
    /// The unit has a unit above it, where a number of the whole node says nothing.
    NotTheTopUnit,
}

#[async_trait]
pub trait NodeNumbersSource: Send + Sync {
    /// How long releases took to reach the owner's nodes, for an attachment at `unit` of `org`.
    async fn release_arrivals(&self, org: &Id, unit: &Id) -> Result<ReleaseArrivals, UnitUnknown>;
    /// The node's weekly limit by day, for an attachment at `unit` of `org`.
    async fn weekly_limit(&self, org: &Id, unit: &Id) -> Result<WeeklyLimit, UnitUnknown>;
}
