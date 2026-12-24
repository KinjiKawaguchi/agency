//! The signed envelopes with no final answer on disk (`KeptStore`): one file for each, named by its envelope id, in a
//! folder of the node and account, both owner only on Unix. A file holds the signed envelope and nothing else.
use crate::file::{make_dir, open_for_write, replace};
use agency_proto::{Envelope, EnvelopeId, Signed};
use desktop_decide::{KeptStore, NotWritten};
use sha2::{Digest, Sha256};
use std::fs::{self, File, TryLockError};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

/// The most an envelope's file may be: far above the longest text an envelope takes. A file above it is not read.
const MOST_BYTES: u64 = 512 * 1024;
const KEPT: &str = "json";
const TEMPORARY: &str = "tmp";
const LOCK: &str = "kept.lock";
/// How long a write waits for the folder's lock. Past it the envelope is not written: it is posted all the same.
const LOCK_WAIT: Duration = Duration::from_secs(2);
const LOCK_RETRY: Duration = Duration::from_millis(20);

/// The envelopes of one account on one node.
#[derive(Clone, Debug)]
pub struct FileKeptStore {
    dir: PathBuf,
}

impl FileKeptStore {
    /// The envelopes of `account` on the node at `origin`, in a folder of their own below `dir`. Nothing is written
    /// until one is kept.
    #[must_use]
    pub fn of(dir: &Path, origin: &str, account: &str) -> Self {
        let mut hasher = Sha256::new();
        for part in [origin, account] {
            hasher.update((part.len() as u64).to_be_bytes());
            hasher.update(part.as_bytes());
        }
        let name: String = hasher.finalize()[..16]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        Self {
            dir: dir.join(name),
        }
    }

    fn file(&self, id: &EnvelopeId, extension: &str) -> PathBuf {
        self.dir.join(format!("{}.{extension}", id.as_str()))
    }

    /// The folder's lock, held until it is dropped: the operating system's, between threads and between processes.
    /// Another's hold on it is waited for no longer than `wait`.
    fn lock(&self, wait: Duration) -> Result<File, NotWritten> {
        let lock = open_for_write(&self.dir.join(LOCK), false).map_err(|_| NotWritten)?;
        let until = Instant::now() + wait;
        loop {
            match lock.try_lock() {
                Ok(()) => return Ok(lock),
                Err(TryLockError::WouldBlock) if Instant::now() < until => {
                    thread::sleep(LOCK_RETRY);
                }
                Err(_) => return Err(NotWritten),
            }
        }
    }
}

impl KeptStore for FileKeptStore {
    /// Oldest first. A file half written when the app ended is removed: it was never posted. While another writes, such
    /// a file may be its own and is left; a read never waits.
    fn load(&self) -> Vec<Signed<Envelope>> {
        let lock = self.lock(Duration::ZERO).ok();
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut kept: Vec<_> = entries
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                if lock.is_some() && path.extension()? == TEMPORARY {
                    let _ = fs::remove_file(&path);
                }
                read_kept(&path)
            })
            .collect();
        kept.sort_by(|one, other| one.body.at.cmp(&other.body.at));
        kept
    }

    fn keep(&self, document: &Signed<Envelope>) -> Result<(), NotWritten> {
        let id = &document.body.id;
        let temporary = self.file(id, TEMPORARY);
        let text = serde_json::to_vec(document).map_err(|_| NotWritten)?;
        make_dir(&self.dir).map_err(|_| NotWritten)?;
        let _lock = self.lock(LOCK_WAIT)?;
        removed(&temporary)?;
        let mut file = open_for_write(&temporary, true).map_err(|_| NotWritten)?;
        file.write_all(&text).map_err(|_| NotWritten)?;
        file.sync_all().map_err(|_| NotWritten)?;
        drop(file);
        replace(&temporary, &self.file(id, KEPT), &self.dir).map_err(|_| NotWritten)
    }

    fn forget(&self, id: &EnvelopeId) -> Result<(), NotWritten> {
        removed(&self.file(id, KEPT))
    }
}

/// Removes the file at `path`; one that is not there is removed.
fn removed(path: &Path) -> Result<(), NotWritten> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(NotWritten),
        _ => Ok(()),
    }
}

/// The envelope in the file at `path`: only of a `.json` file that is named by the id of the envelope in it, since that
/// name is what drops it.
fn read_kept(path: &Path) -> Option<Signed<Envelope>> {
    if path.extension()? != KEPT {
        return None;
    }
    let mut text = Vec::new();
    File::open(path)
        .ok()?
        .take(MOST_BYTES + 1)
        .read_to_end(&mut text)
        .ok()?;
    if u64::try_from(text.len()).ok()? > MOST_BYTES {
        return None;
    }
    let document: Signed<Envelope> = serde_json::from_slice(&text).ok()?;
    (path.file_stem()? == document.body.id.as_str()).then_some(document)
}
