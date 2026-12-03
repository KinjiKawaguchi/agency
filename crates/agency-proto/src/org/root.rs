//! The org root: its keys, and a recovery that waits.
use crate::ids::Id;
use crate::keys::PublicKey;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Root {
    pub account: Id,
    pub public_key: PublicKey,
    /// The recovery key: a second key, kept only as written words, that may move the root after a wait
    /// (`RECOVERY_WAIT_SECONDS`) and do nothing else. Left out when the org has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub recovery: Option<PublicKey>,
    /// A recovery that was started and waits: what it will change. Only the recovery key sets it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pending: Option<PendingRoot>,
    /// The key that marks a unit-signed version's place in the chain (`unit_keys`). Only the root key sets it, and a
    /// recovery moves it. Left out when the org has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sequencer: Option<PublicKey>,
    /// The units whose heads may sign the changes below them (`unit_keys`). Only the root key sets them, and a
    /// finished recovery clears them. Left out when there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<crate::unit_keys::Delegation>>", optional)]
    pub delegations: Vec<crate::unit_keys::Delegation>,
    /// The units whose agents may change what is below them (`agent_unit_keys`). Only the root key sets them, a
    /// holder removes one below its own, and a finished recovery clears them. Left out when there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<crate::agent_unit_keys::AgentDelegation>>", optional)]
    pub agent_delegations: Vec<crate::agent_unit_keys::AgentDelegation>,
}

impl Root {
    /// A root with no recovery key.
    pub fn new(account: Id, public_key: PublicKey) -> Self {
        Self {
            account,
            public_key,
            recovery: None,
            pending: None,
            sequencer: None,
            delegations: vec![],
            agent_delegations: vec![],
        }
    }

    pub fn with_recovery(self, recovery: PublicKey) -> Self {
        Self {
            recovery: Some(recovery),
            ..self
        }
    }
}

/// What a started recovery changes in `root` once its wait is over: a new root key, a new recovery
/// key, or both.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PendingRoot {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub public_key: Option<PublicKey>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub recovery: Option<PublicKey>,
    /// A new sequencer key, which the finished recovery sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sequencer: Option<PublicKey>,
}

/// How long, by its own clock, a node holds a started recovery before it takes the version that
/// finishes it: 72 hours, in which the current root cancels it by signing any version.
pub const RECOVERY_WAIT_SECONDS: i64 = 72 * 60 * 60;
