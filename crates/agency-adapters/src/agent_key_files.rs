//! Where the node keeps the agent keys its owner granted (`agent-keys.json`, `docs/data.md`): public keys only, with
//! each grant's team, participant, times and last caller. `agent-keys.lock` beside it is what a writer holds.
use crate::files::{io_error, write_json, DataDir};
use agency_core::agent_keys::AgentKeyGrant;
use agency_core::error::Result;
use agency_core::ports::AgentKeyStore;
use std::fs;

/// The grants.
const AGENT_KEYS: &str = "agent-keys.json";
/// The lock a writer of the grants holds. Not `agent-keys.json` itself, which is replaced by a rename: a lock is of
/// the file it was taken on.
const AGENT_KEYS_LOCK: &str = "agent-keys.lock";

impl AgentKeyStore for DataDir {
    fn agent_keys(&self) -> Result<Vec<AgentKeyGrant>> {
        let path = self.root().join(AGENT_KEYS);
        match fs::read_to_string(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
            Err(error) => Err(io_error(&path, error)),
            Ok(text) => serde_json::from_str(&text).map_err(|error| io_error(&path, error)),
        }
    }

    fn save_agent_keys(&self, grants: &[AgentKeyGrant]) -> Result<()> {
        write_json(&self.root().join(AGENT_KEYS), grants)
    }

    fn lock_agent_keys(&self, wait: bool) -> Result<Option<Box<dyn Send>>> {
        let root = self.root();
        fs::create_dir_all(root).map_err(|error| io_error(root, error))?;
        crate::org_versions::lock_file(&root.join(AGENT_KEYS_LOCK), AGENT_KEYS, wait)
    }
}
