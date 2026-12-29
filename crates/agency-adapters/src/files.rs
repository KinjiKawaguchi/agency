//! The node's data directory. Writes go to a temporary file that then replaces the target, so readers never
//! see a half-written file. The account key file and the directory are readable only by their owner.
use crate::org_cache::OrgCache;
use agency_core::{Error, Result};
use agency_proto::AccountKey;
use serde::Serialize;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) fn io_error(path: &Path, error: impl std::fmt::Display) -> Error {
    Error::internal(format!("{}: {error}", path.display()))
}

/// The name next to `path` that a write of `path` by this thread goes through: this process's id and this thread's.
/// A write is made within one thread with no wait in it, so two writers at once (two processes, two threads) never
/// share a name, and only a whole file is put in place.
pub fn temp_path(path: &Path) -> PathBuf {
    let thread = format!("{:?}", std::thread::current().id());
    let thread: String = thread.chars().filter(char::is_ascii_digit).collect();
    path.with_extension(format!("tmp-{}-{thread}", std::process::id()))
}

/// Writes `value` as the whole contents of `path`, synced, so that a power loss leaves the old file or the new one
/// (`durable_write`).
pub fn write_json<T: Serialize + ?Sized>(path: &Path, value: &T) -> Result<()> {
    let text = serde_json::to_string_pretty(value).map_err(|error| io_error(path, error))? + "\n";
    crate::durable_write::write_synced(path, &text)
}

fn remove(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(io_error(path, error)),
        _ => Ok(()),
    }
}

/// A node's data directory, with the org definitions it read kept parsed (`OrgCache`), shared by its clones, and how
/// long the node that serves tries for the lock of an org's versions.
#[derive(Clone, Debug)]
pub struct DataDir(PathBuf, Arc<OrgCache>, std::time::Duration);

impl DataDir {
    pub fn new(root: PathBuf) -> Self {
        Self(root, Arc::default(), crate::org_versions::LOCK_TRY)
    }

    /// The same directory, whose lock of an org's versions is tried for `limit` before it is called busy (two seconds
    /// otherwise). For code that holds the lock from outside for as long as it needs: no file, variable or request
    /// sets it.
    pub fn with_versions_try(self, limit: std::time::Duration) -> Self {
        Self(self.0, self.1, limit)
    }

    /// A data directory whose org definitions are kept by `cache`, for a test to choose how files are told apart.
    #[cfg(test)]
    pub(crate) fn with_org_cache(root: PathBuf, cache: OrgCache) -> Self {
        Self(root, Arc::new(cache), crate::org_versions::LOCK_TRY)
    }

    pub fn root(&self) -> &Path {
        &self.0
    }

    pub fn config_path(&self) -> PathBuf {
        self.0.join("config.json")
    }

    fn key_path(&self) -> PathBuf {
        self.0.join("account.key")
    }

    pub fn load_key(&self) -> Result<AccountKey> {
        let path = self.key_path();
        let raw = fs::read_to_string(&path).map_err(|error| io_error(&path, error))?;
        AccountKey::from_encoded(&raw)
            .ok_or_else(|| Error::internal("the account key file is malformed"))
    }

    pub fn create_key(&self) -> Result<AccountKey> {
        let private = fs::Permissions::from_mode(0o700);
        fs::create_dir_all(&self.0)
            .and_then(|()| fs::set_permissions(&self.0, private))
            .map_err(|error| io_error(&self.0, error))?;
        let key = AccountKey::generate();
        let path = self.key_path();
        fs::write(&path, key.encoded() + "\n")
            .and_then(|()| fs::set_permissions(&path, fs::Permissions::from_mode(0o600)))
            .map_err(|error| io_error(&path, error))?;
        Ok(key)
    }

    fn device_key_path(&self) -> PathBuf {
        self.0.join("cli-device.key")
    }

    /// The CLI device's key, if this node has one.
    pub fn load_device_key(&self) -> Result<Option<AccountKey>> {
        let path = self.device_key_path();
        if !path.exists() {
            return Ok(None);
        }
        let raw = fs::read_to_string(&path).map_err(|error| io_error(&path, error))?;
        AccountKey::from_encoded(&raw)
            .map(Some)
            .ok_or_else(|| Error::internal("the CLI device key file is malformed"))
    }

    /// Makes the CLI device's key. The file is created readable only by its owner, and never replaced.
    pub fn create_device_key(&self) -> Result<AccountKey> {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let key = AccountKey::generate();
        let path = self.device_key_path();
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .and_then(|mut file| file.write_all((key.encoded() + "\n").as_bytes()))
            .map_err(|error| io_error(&path, error))?;
        Ok(key)
    }

    pub(crate) fn dir(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

mod applied;
mod config;
mod decisions;
mod guests;
mod invites;
mod node_records;
mod org_archive;
mod orgs;
mod outbox;
mod outcomes;
mod pending_roots;
mod push;
mod replicas;
mod timelines;

#[cfg(test)]
mod versions_try_tests {
    use super::DataDir;
    use agency_proto::Id;
    use std::time::{Duration, Instant};

    fn acme() -> Id {
        Id::parse("acme").unwrap()
    }

    #[test]
    fn the_lock_of_the_versions_is_tried_for_two_seconds_unless_code_says_otherwise() {
        assert_eq!(crate::org_versions::LOCK_TRY, Duration::from_secs(2));
        assert_eq!(
            DataDir::new(std::path::PathBuf::new()).2,
            crate::org_versions::LOCK_TRY
        );
    }

    #[test]
    fn a_shorter_try_is_the_one_the_lock_gives_up_after() {
        use agency_core::ports::OrgStore;
        let dir = tempfile::tempdir().unwrap();
        let data = DataDir::new(dir.path().to_owned()).with_versions_try(Duration::from_millis(1));
        let held = data.lock_versions(&acme(), true).unwrap().expect("taken");
        let started = Instant::now();
        let busy = data.lock_versions(&acme(), false).unwrap();
        assert!(busy.is_none(), "another still holds it");
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "given up after the try that was set, not after the default: {:?}",
            started.elapsed()
        );
        drop(held);
    }
}
