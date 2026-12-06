//! Where the node keeps the agent keys its owner granted (`agent-keys.json`, `docs/data.md`): public keys only, with
//! each grant's team, participant, times and last caller; and the requests agents filed with a key (`agent-asks.json`).
//! `agent-keys.lock` beside them is what a writer of either holds.
use crate::files::{io_error, write_json, DataDir};
use agency_core::agent_keys::{AgentAsk, AgentKeyGrant};
use agency_core::error::Result;
use agency_core::ports::AgentKeyStore;
use serde::de::DeserializeOwned;
use std::fs;
use std::path::Path;

/// The grants.
const AGENT_KEYS: &str = "agent-keys.json";
/// The requests filed with a key.
const AGENT_ASKS: &str = "agent-asks.json";
/// The lock a writer of the grants holds. Not `agent-keys.json` itself, which is replaced by a rename: a lock is of
/// the file it was taken on.
const AGENT_KEYS_LOCK: &str = "agent-keys.lock";

impl AgentKeyStore for DataDir {
    fn agent_keys(&self) -> Result<Vec<AgentKeyGrant>> {
        read_list(&self.root().join(AGENT_KEYS))
    }

    fn save_agent_keys(&self, grants: &[AgentKeyGrant]) -> Result<()> {
        write_json(&self.root().join(AGENT_KEYS), grants)
    }

    fn lock_agent_keys(&self, wait: bool) -> Result<Option<Box<dyn Send>>> {
        let root = self.root();
        fs::create_dir_all(root).map_err(|error| io_error(root, error))?;
        crate::org_versions::lock_file(&root.join(AGENT_KEYS_LOCK), AGENT_KEYS, wait)
    }

    fn agent_asks(&self) -> Result<Vec<AgentAsk>> {
        read_list(&self.root().join(AGENT_ASKS))
    }

    fn save_agent_asks(&self, asks: &[AgentAsk]) -> Result<()> {
        write_json(&self.root().join(AGENT_ASKS), asks)
    }
}

/// A list kept as JSON: empty when the file is not there, an error when it does not parse.
fn read_list<T: DeserializeOwned>(path: &Path) -> Result<Vec<T>> {
    match fs::read_to_string(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(error) => Err(io_error(path, error)),
        Ok(text) => serde_json::from_str(&text).map_err(|error| io_error(path, error)),
    }
}
