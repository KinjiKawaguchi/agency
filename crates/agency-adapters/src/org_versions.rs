//! Each org's versions are kept once (agency#794): a version file is put in place only when its number is free, and
//! the writers of a version hold a lock of the org's versions across processes. The store's `save_org` and
//! `lock_versions` are these.
use crate::files::{io_error, read_json, temp_path};
use agency_core::{Error, ErrorKind, Result};
use agency_proto::org::SignedOrg;
use agency_proto::Id;
use std::fs;
use std::path::Path;

/// The lock of `org`'s versions, in the directory `dir` of the orgs: waited for with `wait`, else `None` while another
/// holds it.
pub(crate) fn lock(dir: &Path, org: &Id, wait: bool) -> Result<Option<Box<dyn Send>>> {
    fs::create_dir_all(dir).map_err(|error| io_error(dir, error))?;
    let path = dir.join(format!("{org}.lock"));
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(|error| io_error(&path, error))?;
    // Held by the open file: released when it is closed, also when the process ends.
    let taken = if wait {
        file.lock()
    } else {
        match file.try_lock() {
            Ok(()) => Ok(()),
            Err(fs::TryLockError::WouldBlock) => return Ok(None),
            Err(fs::TryLockError::Error(error)) => Err(error),
        }
    };
    match taken {
        Ok(()) => Ok(Some(Box::new(file))),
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

/// A lock of the file at `path`, across processes, waited for: the writers of `what` take it from reading it to
/// writing it back. It is held only for that, never across a wait for anything else.
pub(crate) fn lock_file(path: &Path, what: &str) -> Result<Box<dyn Send>> {
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(|error| io_error(path, error))?;
    match file.lock() {
        Ok(()) => Ok(Box::new(file)),
        // A file system that keeps no file locks: writers then do not wait for each other.
        Err(error) if gives_no_locks(&error) => {
            eprintln!(
                "agency: {} cannot be locked on this file system ({error}); commands that change {what} at once may lose a change",
                path.display()
            );
            Ok(Box::new(()))
        }
        Err(error) => Err(io_error(path, error)),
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

/// Whether the version kept at `path` is `doc`; another one there is refused, and the writer is told to run again.
fn is_kept(path: &Path, doc: &SignedOrg) -> Result<()> {
    let kept: Option<SignedOrg> = read_json(path);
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
