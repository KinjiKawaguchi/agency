//! The node's settings file and its lock.
use super::{io_error, write_json, DataDir};
use agency_core::config::NodeConfig;
use agency_core::data_format::{is_unknown_setting, unknown_setting};
use agency_core::ports::ConfigStore;
use agency_core::{Error, Result};
use std::fs;

impl ConfigStore for DataDir {
    fn load_config(&self) -> Result<NodeConfig> {
        let path = self.config_path();
        let cannot_read = || {
            Error::internal(format!(
                "cannot read {} (create it with agency init)",
                path.display()
            ))
        };
        let text = fs::read_to_string(&path).map_err(|_| cannot_read())?;
        serde_json::from_str(&text).map_err(|error| {
            let reading_error = error.to_string();
            if is_unknown_setting(&reading_error) {
                unknown_setting(&reading_error)
            } else {
                cannot_read()
            }
        })
    }

    fn save_config(&self, config: &NodeConfig) -> Result<()> {
        write_json(&self.config_path(), config)
    }

    fn lock_config(&self, wait: bool) -> Result<Option<Box<dyn Send>>> {
        // Not `config.json` itself, which is replaced by a rename: a lock is of the file it was taken on.
        let path = self.config_path().with_extension("lock");
        let dir = path
            .parent()
            .ok_or_else(|| io_error(&path, "no parent directory"))?;
        fs::create_dir_all(dir).map_err(|error| io_error(dir, error))?;
        crate::org_versions::lock_file(&path, "config.json", wait)
    }
}
