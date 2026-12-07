//! What the plugin "development numbers" is given of the node ("Development numbers" of "The plugins built into the
//! node" in docs/protocol.md): the numbers of the teams of one unit, and nothing else of the node. The plugin never
//! holds the node, a store or a file: this port is the whole of what it reads.
use crate::delivery::DevelopmentNumbers;
use agency_proto::Id;
use async_trait::async_trait;

/// Why a team that runs on this node has no numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotRead {
    /// No repository is configured for the team.
    NoRepositories,
    /// Its delivery numbers could not be read. What the source said is never passed on.
    NotAvailable,
}

/// What is known of one team of the unit.
#[derive(Clone, Debug, PartialEq)]
pub enum TeamReading {
    /// The last 7 days. The time to ship and the cost per item are `None` when not known; `merges` is a count.
    Read(DevelopmentNumbers),
    /// The team runs on another node: it is named and not read.
    OnAnotherNode,
    NotRead(NotRead),
}

#[derive(Clone, Debug, PartialEq)]
pub struct TeamNumbers {
    pub team: Id,
    pub label: String,
    pub reading: TeamReading,
}

/// The org is not written in units on this node, or it does not name the unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitUnknown;

#[async_trait]
pub trait DevelopmentSource: Send + Sync {
    /// The numbers of each team of `unit`: its own team when it has one, then the teams of the units below it, in the
    /// definition's order. Waits at most 10 seconds for the delivery numbers of a team.
    async fn numbers_of(&self, org: &Id, unit: &Id) -> Result<Vec<TeamNumbers>, UnitUnknown>;
}
