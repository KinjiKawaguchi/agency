//! What the plugin "delivery numbers" is given of the node ("Delivery numbers" of "The plugins built into the node" in
//! docs/protocol.md): the day numbers of the team one unit itself holds, and nothing else of the node. The port has no
//! way to name another team, and none to ask for the node's numbers as a whole.
use super::{NotRead, UnitUnknown};
use crate::delivery::DayNumbers;
use agency_proto::Id;
use async_trait::async_trait;

/// What is known of the days of a unit's own team.
#[derive(Clone, Debug, PartialEq)]
pub enum DeliveryDays {
    /// The finished days the delivery source was read after, oldest first.
    Read(Vec<DayNumbers>),
    /// The unit holds no team. The teams of the units below it are not its own.
    NoTeam,
    /// The team runs on another node: its numbers are that node's.
    OnAnotherNode,
    NotRead(NotRead),
}

#[async_trait]
pub trait DeliveryDaysSource: Send + Sync {
    /// The days of the team `unit` of `org` holds. Waits at most 10 seconds for the delivery source.
    async fn days_of(&self, org: &Id, unit: &Id) -> Result<DeliveryDays, UnitUnknown>;
}
