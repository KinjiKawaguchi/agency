//! The observations of an org's outcomes and its ship ledger, in files only this account can read.
use super::{io_error, DataDir};
use crate::strict_read::read_lines_strict;
use agency_core::ports::{OutcomeStore, ShipLedger, ShipRecord};
use agency_core::Result;
use agency_proto::observation::Observation;
use agency_proto::Id;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

impl DataDir {
    fn outcome_path(&self, org: &Id) -> PathBuf {
        self.dir("outcomes").join(format!("{org}.jsonl"))
    }

    fn ships_path(&self, org: &Id) -> PathBuf {
        self.dir("outcomes").join(format!("{org}.ships.jsonl"))
    }

    /// Appends one line to a file of the `outcomes` directory, which only this account can read: the
    /// directory is 0700 and the file 0600.
    fn append_private_line(&self, path: &Path, line: &str) -> Result<()> {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let dir = self.dir("outcomes");
        fs::create_dir_all(&dir)
            .and_then(|()| fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)))
            .map_err(|error| io_error(&dir, error))?;
        fs::OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .open(path)
            .and_then(|mut file| {
                file.write_all(line.as_bytes())?;
                file.write_all(b"\n")?;
                file.sync_all()
            })
            .map_err(|error| io_error(path, error))
    }
}

impl OutcomeStore for DataDir {
    /// The lines of `outcomes/<org>.jsonl`. A line that does not parse is an error that names its number: what it holds
    /// is never shown, since it may be a business number.
    fn observations(&self, org: &Id) -> Result<Vec<Observation>> {
        read_lines_strict(&self.outcome_path(org))
    }

    fn append_observation(&self, org: &Id, observation: &Observation) -> Result<()> {
        let path = self.outcome_path(org);
        let line = serde_json::to_string(observation).map_err(|error| io_error(&path, error))?;
        self.append_private_line(&path, &line)
    }
}

impl ShipLedger for DataDir {
    /// The lines of `outcomes/<org>.ships.jsonl`; a line that does not parse is an error that names its number.
    fn ships(&self, org: &Id) -> Result<Vec<ShipRecord>> {
        read_lines_strict(&self.ships_path(org))
    }

    fn append_ship(&self, org: &Id, record: &ShipRecord) -> Result<()> {
        let path = self.ships_path(org);
        let line = serde_json::to_string(record).map_err(|error| io_error(&path, error))?;
        self.append_private_line(&path, &line)
    }
}
