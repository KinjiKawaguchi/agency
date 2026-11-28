//! Each org's versions are kept once (agency#794): a version file is put in place only when its number is free, and
//! the writers of a version hold a lock of the org's versions across processes. The store's `save_org` and
//! `lock_versions` are these.
use crate::files::{io_error, read_json, temp_path};
use agency_core::{Error, ErrorKind, Result};
use agency_proto::org::SignedOrg;
use agency_proto::Id;
use std::fs;
use std::path::Path;

/// The lock of `org`'s versions, in the directory `dir` of the orgs.
pub(crate) fn lock(dir: &Path, org: &Id) -> Result<Box<dyn Send>> {
    fs::create_dir_all(dir).map_err(|error| io_error(dir, error))?;
    let path = dir.join(format!("{org}.lock"));
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(|error| io_error(&path, error))?;
    // Held by the open file: released when it is closed, also when the process ends.
    match file.lock() {
        Ok(()) => Ok(Box::new(file)),
        // A file system that keeps no file locks (an NFS mount without its lock service): commands then run
        // without waiting for each other, and the one that loses is refused by `save_org` and told to run again.
        Err(error) if gives_no_locks(&error) => {
            eprintln!(
                    "agency: {} cannot be locked on this file system ({error}); commands that change org {org} at once may be asked to run again",
                    path.display()
                );
            Ok(Box::new(()))
        }
        Err(error) => Err(io_error(&path, error)),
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
    fs::write(&tmp, text).map_err(|error| io_error(&tmp, error))?;
    let linked = fs::hard_link(&tmp, path);
    let _ = fs::remove_file(&tmp);
    match linked {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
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
        Err(error) => Err(io_error(path, error)),
    }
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
