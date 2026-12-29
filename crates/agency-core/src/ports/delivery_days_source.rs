//! What the plugin "delivery numbers" is given of the node ("Delivery numbers" of "The plugins built into the node" in
//! docs/protocol.md): the day numbers and the open issues of the team one unit itself holds, and nothing else of the
//! node. The port takes any org and unit: what holds a read to the attachment's own team is that the plugin passes
//! the org and unit of its request, and that the node answers for the team that unit itself holds. It has no way to
//! ask for the node's numbers as a whole.
use super::{NotRead, OpenIssues, UnitUnknown};
use crate::delivery::DayNumbers;
use agency_proto::{Date, Id};
use async_trait::async_trait;

/// An issue open longer than this many days is counted apart.
pub const OLD_ISSUE_DAYS: u32 = 14;

/// The open issues of the team's repositories, as far as they can be told as the team's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Issues {
    /// Counted now; `older` are those open longer than [`OLD_ISSUE_DAYS`] days.
    Counted(OpenIssues),
    /// The team shares its repositories with other teams (`teamField`), so an issue cannot be told as this team's.
    Shared,
    NotRead,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TeamDays {
    /// The finished days the delivery source was read after, oldest first.
    pub days: Vec<DayNumbers>,
    /// The day the issues were counted on: the node's today.
    pub today: Date,
    pub issues: Issues,
}

/// How long the requests decided on one finished day had waited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wait {
    /// The median, over those decisions, of when it was applied minus when it was asked.
    pub median_seconds: u64,
    /// The decisions of the day whose wait is known.
    pub decisions: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayWait {
    pub date: Date,
    pub wait: Wait,
}

/// What is known of a unit's own team.
#[derive(Clone, Debug, PartialEq)]
pub enum DeliveryDays {
    Read(TeamDays),
    /// The unit holds no team. The teams of the units below it are not its own.
    NoTeam,
    /// The team runs on another node: its numbers are that node's.
    OnAnotherNode,
    NotRead(NotRead),
}

#[async_trait]
pub trait DeliveryDaysSource: Send + Sync {
    /// What is known of the team `unit` of `org` holds. Waits at most 10 seconds for the delivery source.
    async fn days_of(&self, org: &Id, unit: &Id) -> Result<DeliveryDays, UnitUnknown>;

    /// The waits of the last finished days of the team `unit` of `org` holds, oldest first, from the record of the
    /// decisions this node applied to it; none for a day without a known wait, and none at all when this node does
    /// not run the team.
    async fn waits_of(&self, org: &Id, unit: &Id) -> Result<Vec<DayWait>, UnitUnknown>;
}
