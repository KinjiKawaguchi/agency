//! The org definitions the node read, kept parsed in memory (agency#1082). Every read of a team checks the org's
//! definition, and parsing the whole file for each read was most of a pass's CPU at a few thousand teams in one org.
//!
//! A copy is kept with what its file was when it was read (device, inode, size, time), and only when that file was
//! older than `SETTLED` then. A write puts a new file in place by a rename, which frees the old file's inode, and a
//! file system may give that inode to the next file at once, within one step of its clock: a file written that
//! quickly after the kept one could match its key. So a copy is never kept of a file younger than the clock's step,
//! and a later write then always has a newer time than any kept copy's file, in this process or another (the rule
//! git uses for its index). This process's own writes go through `write`, which drops the copy and counts the write,
//! so a load that took its key before the write keeps nothing of what it read.
use agency_core::{Error, Result};
use agency_proto::org::SignedOrg;
use agency_proto::Id;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime};

/// How much older than the moment it is read a file must be for its copy to be kept: well past the step of a file
/// system's clock.
pub const SETTLED: Duration = Duration::from_secs(2);

/// What a definition's file was when it was read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileKey {
    pub device: u64,
    pub id: u64,
    pub len: u64,
    pub modified: Option<SystemTime>,
}

#[cfg(unix)]
fn key_of(path: &Path) -> Option<FileKey> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(path).ok()?;
    Some(FileKey {
        device: meta.dev(),
        id: meta.ino(),
        len: meta.len(),
        modified: meta.modified().ok(),
    })
}

/// Elsewhere a file has no id to tell a new one by, so nothing is kept.
#[cfg(not(unix))]
fn key_of(_path: &Path) -> Option<FileKey> {
    None
}

/// The kept copies, and how many times this process wrote each org's file.
#[derive(Debug, Default)]
struct Kept {
    copies: HashMap<Id, (FileKey, Arc<SignedOrg>)>,
    writes: HashMap<Id, u64>,
}

/// The parsed definition of each org, with the file it was read from.
#[derive(Debug)]
pub struct OrgCache {
    kept: Mutex<Kept>,
    stat: fn(&Path) -> Option<FileKey>,
    now: fn() -> SystemTime,
    read: fn(&Path) -> Result<Option<SignedOrg>>,
}

impl Default for OrgCache {
    fn default() -> Self {
        Self::with(key_of, SystemTime::now)
    }
}

impl OrgCache {
    /// A cache that reads a file's key with `stat` and the time with `now`.
    pub fn with(stat: fn(&Path) -> Option<FileKey>, now: fn() -> SystemTime) -> Self {
        Self {
            kept: Mutex::default(),
            stat,
            now,
            read: read_org,
        }
    }

    /// The same, reading a file with `read`, for a test to act between a read and what follows it.
    #[cfg(test)]
    fn reading_with(self, read: fn(&Path) -> Result<Option<SignedOrg>>) -> Self {
        Self { read, ..self }
    }

    /// The definition of `org` in `path`: the kept copy while the file is the one it was read from, else read again.
    /// The file is parsed without the lock, so a read of one org never waits for another's parse; a copy is kept only
    /// when no `write` of this process came between its key and its read. A file that is there and cannot be read is
    /// an error, never taken for none, and leaves no copy.
    pub fn load(&self, org: &Id, path: &Path) -> Result<Option<Arc<SignedOrg>>> {
        let Some(key) = (self.stat)(path) else {
            self.kept().copies.remove(org);
            return Ok((self.read)(path)?.map(Arc::new));
        };
        let writes = {
            let mut kept = self.kept();
            if let Some((kept_key, doc)) = kept.copies.get(org) {
                if *kept_key == key {
                    return Ok(Some(doc.clone()));
                }
            }
            kept.copies.remove(org);
            kept.writes.get(org).copied()
        };
        let read_at = (self.now)();
        let Some(doc) = (self.read)(path)? else {
            return Ok(None);
        };
        let doc = Arc::new(doc);
        let mut kept = self.kept();
        if is_settled(&key, read_at) && kept.writes.get(org).copied() == writes {
            kept.copies.insert(org.clone(), (key, doc.clone()));
        }
        Ok(Some(doc))
    }

    /// Writes `org`'s file with `write` under the cache's lock, drops its copy and counts the write: the next load
    /// reads the new file, and a load already under way keeps nothing.
    pub fn write<T>(&self, org: &Id, write: impl FnOnce() -> T) -> T {
        let mut kept = self.kept();
        let written = write();
        kept.copies.remove(org);
        *kept.writes.entry(org.clone()).or_default() += 1;
        written
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// The definition in the file at `path`, named with its folder: `<org>.json` alone could be another file of the node.
pub(crate) fn read_org(path: &Path) -> Result<Option<SignedOrg>> {
    crate::strict_read::read_one_strict(path)
        .map_err(|error| Error::internal(format!("orgs/{}", error.message)))
}

/// Whether the file was older than `SETTLED` at `read_at`.
fn is_settled(key: &FileKey, read_at: SystemTime) -> bool {
    key.modified
        .and_then(|modified| read_at.duration_since(modified).ok())
        .is_some_and(|age| age > SETTLED)
}

#[cfg(test)]
mod tests;
