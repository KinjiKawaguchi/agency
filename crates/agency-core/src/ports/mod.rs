//! Ports: everything a use case needs from outside the domain. Adapters implement them.
use crate::config::NodeConfig;
use crate::error::Result;
use agency_proto::clock::OffsetDateTime;
use async_trait::async_trait;

mod built_in_plugin;
mod delivery_days_source;
mod development_source;
mod diagnostics;
mod keys;
mod node_numbers_source;
mod notices;
mod partial_runtime;
mod peers;
mod plugin_runner;
mod runtime;
mod sources;
mod store;

pub use built_in_plugin::{BuiltInKey, BuiltInPlugin};
pub use delivery_days_source::{
    DayWait, DeliveryDays, DeliveryDaysSource, Issues, TeamDays, Wait, OLD_ISSUE_DAYS,
};
pub use development_source::{DevelopmentSource, NotRead, TeamNumbers, TeamReading, UnitUnknown};
pub use diagnostics::{Appended, DiagnosticStore, NotAppended};
pub use keys::{AllowedSigner, RootKeys, RootSigner, SequencerKeys, SuspendedKey, UnitMark};
pub use node_numbers_source::{
    ArrivalDay, LimitDay, NodeNumbersSource, ReleaseArrivals, WeeklyLimit,
};
pub use notices::{Journal, Notifier};
pub use partial_runtime::PartialRuntime;
pub use peers::{DefinitionAccess, PeerError, Peers, Sign, ViewRead};
pub use plugin_runner::{PluginFailure, PluginRunner};
pub use runtime::{not_offered, NodeWriteError, TeamRuntime};
pub use sources::{
    Behind, DeliveryError, DeliverySource, FundingSource, OpenIssues, OpenRequest, ReleaseCut,
    RepoFacts, UsageReading, NOT_READ_HERE, STILL_BEING_READ,
};
pub use store::{
    AboutStore, AgentKeyStore, AppliedLog, AuditStore, BoundReaderStore, ClaimStore,
    ClientsSeenStore, ConversationStore, DecisionLogStore, DeviceClientStore, DeviceRequestStore,
    GuestStore, HoldStore, InviteStore, OrgStore, OutboxBell, OutboxStore, OutcomeStore,
    OwnOriginStore, PendingRootStore, PluginStore, PushStore, ReleaseStore, ReplicaStore,
    ShipLedger, ShipRecord, Store, TakenEnvelope, TakenMessage, TimelineAgents, TimelineStore,
    TimelineTeams,
};

pub trait Clock: Send + Sync {
    fn now(&self) -> OffsetDateTime;

    /// The node's time zone, as the offset from UTC now. The days of the delivery reports are its
    /// calendar days. UTC unless the clock knows better.
    fn utc_offset(&self) -> agency_proto::clock::UtcOffset {
        agency_proto::clock::UtcOffset::UTC
    }

    /// Done once `wait` has passed on the wall clock, whatever `now` says: how a use case stops waiting for an answer
    /// that does not come.
    fn sleep(&self, wait: std::time::Duration) -> futures_util::future::BoxFuture<'static, ()>;
}

pub trait Random: Send + Sync {
    /// 16 bytes from a cryptographically secure source.
    fn bytes16(&self) -> [u8; 16];
}

/// Serializes the writers of org definitions, invites, and applied envelopes (one writer each).
#[async_trait]
pub trait WriteLock: Send + Sync {
    /// Held until the returned guard is dropped.
    async fn lock(&self) -> Box<dyn Send + '_>;
}

pub trait ConfigStore {
    fn load_config(&self) -> Result<NodeConfig>;
    fn save_config(&self, config: &NodeConfig) -> Result<()>;
    /// Held, for this process and every other one on this data directory, until the guard is dropped: a writer of
    /// the configuration takes it before it reads the file and keeps it until it has written it back, so a change by
    /// another process (a command of the CLI, the node that serves) is neither lost nor overwritten. With `wait` it
    /// blocks until the holder lets go (a command of the CLI); without, it tries for a couple of seconds and answers
    /// `None` while another still holds it (the node that serves, which never stalls on a holder that is alive).
    fn lock_config(&self, wait: bool) -> Result<Option<Box<dyn Send>>>;
}
