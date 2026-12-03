//! What runs the commands of the plugins available on this node (`agency-plugin/1`, "How a command is run" of
//! "Plugins" in docs/protocol.md). The adapter is the boundary the protocol draws around a command: its argv, an
//! environment of `PATH` and its keys, a directory of its own, one deadline, and an answer read within its limits.
use crate::config::PluginConfig;
use agency_proto::plugin::{BadAnswer, Description, ReadAnswer, ReadRequest, UnreadableReason};
use async_trait::async_trait;

/// Why a call gave no answer: the node's own words, never the command's (its `error.message`, its stdout of a failed
/// call and its standard error are never kept, logged or shown).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PluginFailure {
    /// A key of the entry is unset or too short to be given, so the command was not run.
    KeyMissing,
    /// The call did not end within the entry's `timeoutSeconds`.
    TimedOut,
    /// The command could not be run, exited with an error, or was stopped.
    Failed,
    /// The command answered with something the node does not take.
    BadAnswer(BadAnswer),
}

impl PluginFailure {
    /// The reason a panel gives for it.
    pub fn reason(&self) -> UnreadableReason {
        match self {
            Self::KeyMissing => UnreadableReason::KeyMissing,
            Self::TimedOut => UnreadableReason::TimedOut,
            Self::Failed => UnreadableReason::Failed,
            Self::BadAnswer(_) => UnreadableReason::BadAnswer,
        }
    }
}

/// Runs a plugin's command, one call of a plugin at a time and a few calls at once.
#[async_trait]
pub trait PluginRunner: Send + Sync {
    /// What the plugin takes and offers (`op: "describe"`).
    async fn describe(&self, plugin: &PluginConfig) -> Result<Description, PluginFailure>;
    /// One read of the plugin for a unit (`op: "read"`). The request's settings are those the plugin's current
    /// description takes: the caller checks them first.
    async fn read(
        &self,
        plugin: &PluginConfig,
        request: &ReadRequest,
    ) -> Result<ReadAnswer, PluginFailure>;
}
