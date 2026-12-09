//! Each org's versions are kept once (agency#794): a version file is put in place only when its number is free, and
//! the writers of a version hold a lock of the org's versions across processes. The store's `save_org` and
//! `lock_versions` are these.
use crate::files::{io_error, temp_path};
use agency_core::{Error, ErrorKind, Result};
use agency_proto::org::SignedOrg;
use agency_proto::Id;
use std::fs;
use std::path::Path;

/// The lock of `org`'s versions, in the directory `dir` of the orgs: waited for with `wait`, else tried for `try_limit`
/// (`LOCK_TRY` unless the data directory was told otherwise) and `None` while another still holds it. The try is not a
/// single one: a holder lets go in a moment, and a child process forked while the lock is held keeps it until it
/// starts its program.
pub(crate) fn lock(
    dir: &Path,
    org: &Id,
    wait: bool,
    try_limit: std::time::Duration,
) -> Result<Option<Box<dyn Send>>> {
    fs::create_dir_all(dir).map_err(|error| io_error(dir, error))?;
    let path = dir.join(format!("{org}.lock"));
    let file = open_lock_file(&path).map_err(|error| io_error(&path, error))?;
    // Held by the open file: released when it is closed, also when the process ends.
    let taken = if wait {
        file.lock().map(|()| true)
    } else {
        try_for(&file, try_limit)
    };
    match taken {
        Ok(true) => Ok(Some(Box::new(file))),
        Ok(false) => Ok(None),
        // A file system that keeps no file locks (an NFS mount without its lock service): writers then do not wait
        // for each other, and the one that loses is refused by `save_org` and told to run again.
        Err(error) if gives_no_locks(&error) => {
            eprintln!(
                "agency: {} cannot be locked on this file system ({error}); commands that change org {org} at once may be asked to run again",
                path.display()
            );
            Ok(Some(Box::new(())))
        }
        Err(error) => Err(io_error(&path, error)),
    }
}

/// How long the node that serves tries for a lock (an org's versions, the configuration) before it says it is busy.
pub(crate) const LOCK_TRY: std::time::Duration = std::time::Duration::from_secs(2);

/// Opens the file of a lock, made for its owner only (the data directory is its owner's too).
fn open_lock_file(path: &Path) -> std::io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.create(true).truncate(false).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

/// A lock of the file at `path`, across processes: `wait` blocks until the holder lets go (a command of the CLI,
/// which waits for another one); without it the lock is tried for a couple of seconds, with the runtime free to run
/// other tasks meanwhile, and `None` says another still holds it (the node that serves, which answers 503 and
/// never stalls on a holder that is alive). A writer holds it only from reading the file to writing it back.
pub(crate) fn lock_file(path: &Path, what: &str, wait: bool) -> Result<Option<Box<dyn Send>>> {
    let file = open_lock_file(path).map_err(|error| io_error(path, error))?;
    let taken = if wait {
        file.lock().map(|()| true)
    } else {
        try_for(&file, LOCK_TRY)
    };
    match taken {
        Ok(true) => Ok(Some(Box::new(file))),
        Ok(false) => Ok(None),
        // A file system that keeps no file locks: writers then do not wait for each other.
        Err(error) if gives_no_locks(&error) => {
            eprintln!(
                "agency: {} cannot be locked on this file system ({error}); commands that change {what} at once may lose a change",
                path.display()
            );
            Ok(Some(Box::new(())))
        }
        Err(error) => Err(io_error(path, error)),
    }
}

/// Tries to lock `file` for up to `limit`; `false` when another holds it for all of that. In a multi-threaded runtime
/// the thread is handed over (`block_in_place`) so that the other tasks go on while this one waits.
fn try_for(file: &fs::File, limit: std::time::Duration) -> std::io::Result<bool> {
    let poll = || -> std::io::Result<bool> {
        let started = std::time::Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(true),
                Err(fs::TryLockError::WouldBlock) => {
                    if started.elapsed() >= limit {
                        return Ok(false);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                Err(fs::TryLockError::Error(error)) => return Err(error),
            }
        }
    };
    match tokio::runtime::Handle::try_current().map(|handle| handle.runtime_flavor()) {
        Ok(tokio::runtime::RuntimeFlavor::MultiThread) => tokio::task::block_in_place(poll),
        _ => poll(),
    }
}

/// Writes the version `doc` at `path` only when no version is there, in one step (a hard link of a written file, which
/// fails when the name is taken), so that of two writers of one version number exactly one is kept. The same
/// version written again is taken as it is; another one is refused and the file left as it was.
pub(crate) fn keep_version_once(path: &Path, doc: &SignedOrg) -> Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io_error(path, "no parent directory"))?;
    fs::create_dir_all(dir).map_err(|error| io_error(dir, error))?;
    let tmp = temp_path(path);
    let text = serde_json::to_string_pretty(doc).map_err(|error| io_error(path, error))? + "\n";
    write_new(&tmp, &text)?;
    let linked = fs::hard_link(&tmp, path);
    let _ = fs::remove_file(&tmp);
    match linked {
        // What was linked is read back: only this writer's own version is taken as kept.
        Ok(()) => is_kept(path, doc),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => is_kept(path, doc),
        Err(error) => Err(io_error(path, error)),
    }
}

/// Writes `text` into a file at `tmp` that this writer makes: the name is this thread's (`temp_path`), so one that is
/// there already was left by a write that stopped, and is removed first, once. A directory or anything else that
/// cannot be removed there makes the write fail.
fn write_new(tmp: &Path, text: &str) -> Result<()> {
    use std::io::Write;
    let create = || {
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(tmp)
    };
    let mut file = match create() {
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            fs::remove_file(tmp).map_err(|error| io_error(tmp, error))?;
            create()
        }
        opened => opened,
    }
    .map_err(|error| io_error(tmp, error))?;
    file.write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|error| io_error(tmp, error))
}

/// Refuses to write `doc` as the current version when the node keeps the version after it (`next` is that version's
/// history file): a copy that lagged behind its file could otherwise take a repost of a version the node already went
/// past, and roll the file back.
pub(crate) fn refuse_older(next: &Path, doc: &SignedOrg) -> Result<()> {
    if !next.exists() {
        return Ok(());
    }
    Err(Error::new(
        ErrorKind::Conflict,
        format!(
            "this node has a version of {} after {}",
            doc.body.org, doc.body.version
        ),
    ))
}

/// Whether the version kept at `path` is `doc`; another one there is refused, and the writer is told to run again.
fn is_kept(path: &Path, doc: &SignedOrg) -> Result<()> {
    let kept: Option<SignedOrg> = crate::strict_read::read_one_strict(path)?;
    if kept.is_some_and(|kept| kept.digest() == doc.digest()) {
        return Ok(());
    }
    Err(Error::new(
        ErrorKind::Conflict,
        format!(
            "version {} of org {} was written by another command at the same time, so nothing of this one was kept: run it again",
            doc.body.version, doc.body.org
        ),
    ))
}

/// Whether a lock was refused because the file system keeps no file locks at all (`ENOLCK`, or a lock it does not
/// support), rather than for another reason, which stays a failure.
fn gives_no_locks(error: &std::io::Error) -> bool {
    const ENOLCK: i32 = if cfg!(target_os = "macos") { 77 } else { 37 };
    error.kind() == std::io::ErrorKind::Unsupported || error.raw_os_error() == Some(ENOLCK)
}

#[cfg(test)]
mod tests {
    use super::gives_no_locks;
    use std::io::{Error, ErrorKind};

    #[test]
    fn only_a_file_system_without_locks_runs_without_one() {
        let enolck = if cfg!(target_os = "macos") { 77 } else { 37 };
        assert!(gives_no_locks(&Error::from_raw_os_error(enolck)));
        assert!(gives_no_locks(&Error::from(ErrorKind::Unsupported)));
        assert!(!gives_no_locks(&Error::from(ErrorKind::PermissionDenied)));
        assert!(!gives_no_locks(&Error::from(ErrorKind::NotFound)));
    }
}
