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

#[async_trait]
pub trait NodeNumbersSource: Send + Sync {
    /// The node's weekly limit by day, for an attachment at `unit` of `org`.
    async fn weekly_limit(&self, org: &Id, unit: &Id) -> Result<WeeklyLimit, UnitUnknown>;
}
