//! Where the node keeps the owner's plugin switches and attachments (`plugins/state.json`, `docs/data.md`): business
//! data of the owner's, so the directory is the account's alone (`0700`) and so is the file (`0600`).
use crate::files::{io_error, temp_path, DataDir};
use agency_core::error::Result;
use agency_core::plugins::PluginState;
use agency_core::ports::PluginStore;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;

/// The switches and attachments, in a directory of their own.
const PLUGIN_STATE: &str = "plugins/state.json";

impl DataDir {
    fn plugin_state_path(&self) -> PathBuf {
        self.root().join(PLUGIN_STATE)
    }
}

impl PluginStore for DataDir {
    /// A file that is not there is none on and none attached; one that is there and cannot be read or parsed is an
    /// error, so that nothing writes over it.
    fn plugin_state(&self) -> Result<PluginState> {
        let path = self.plugin_state_path();
        match fs::read_to_string(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Ok(PluginState::default())
            }
            Err(error) => Err(io_error(&path, error)),
            Ok(text) => serde_json::from_str(&text).map_err(|error| io_error(&path, error)),
        }
    }

    /// The whole state, written beside the file and put in its place by a rename, so a reader sees one or the other.
    fn save_plugin_state(&self, state: &PluginState) -> Result<()> {
        let path = self.plugin_state_path();
        let dir = path
            .parent()
            .ok_or_else(|| io_error(&path, "no parent directory"))?;
        fs::create_dir_all(dir)
            .and_then(|()| fs::set_permissions(dir, fs::Permissions::from_mode(0o700)))
            .map_err(|error| io_error(dir, error))?;
        let text =
            serde_json::to_string_pretty(state).map_err(|error| io_error(&path, error))? + "\n";
        let tmp = temp_path(&path);
        fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)
            .and_then(|mut file| {
                file.write_all(text.as_bytes())?;
                file.sync_all()
            })
            .map_err(|error| io_error(&tmp, error))?;
        fs::rename(&tmp, &path).map_err(|error| io_error(&path, error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::Id;

    fn mode(path: &std::path::Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn the_state_is_kept_whole_in_the_accounts_own_directory_and_file() {
        let dir = tempfile::tempdir().unwrap();
        let data = DataDir::new(dir.path().to_owned());
        assert_eq!(
            data.plugin_state().unwrap(),
            PluginState::default(),
            "none kept is none"
        );
        let state = PluginState {
            on: [Id::parse("uptime").unwrap()].into(),
            attachments: vec![],
        };
        data.save_plugin_state(&state).unwrap();
        assert_eq!(data.plugin_state().unwrap(), state);
        assert_eq!(mode(&dir.path().join("plugins")), 0o700);
        assert_eq!(mode(&dir.path().join("plugins/state.json")), 0o600);
        let names: Vec<_> = fs::read_dir(dir.path().join("plugins"))
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(names, ["state.json"], "nothing else left beside it");
    }

    #[test]
    fn a_state_that_cannot_be_read_is_an_error_and_is_never_written_over_by_a_read() {
        let dir = tempfile::tempdir().unwrap();
        let data = DataDir::new(dir.path().to_owned());
        fs::create_dir_all(dir.path().join("plugins")).unwrap();
        fs::write(dir.path().join("plugins/state.json"), "{ not json").unwrap();
        assert!(data.plugin_state().is_err());
        assert_eq!(
            fs::read_to_string(dir.path().join("plugins/state.json")).unwrap(),
            "{ not json"
        );
    }
}
