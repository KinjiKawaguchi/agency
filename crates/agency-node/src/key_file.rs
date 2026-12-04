//! A private key file, read the way ssh reads one: the directory it is in is opened first and must be the user's own
//! and writable by no one else; the file is opened in that directory without following a symbolic link, and what is
//! checked is that open file (its `fstat`), which is then the one read: a regular file the running user owns, that the
//! group and others can neither read nor write, with no extended ACL.
use anyhow::{bail, Context, Result};
use rustix::fs::{FileType, Mode, OFlags, Stat};
use std::io::Read;
use std::os::fd::{AsFd, OwnedFd};
use std::path::Path;

/// The text of the private key file at `path`, refused with why when any check fails.
pub fn read_private(path: &Path) -> Result<String> {
    let name = path
        .file_name()
        .with_context(|| format!("{} names no file", path.display()))?;
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let directory = rustix::fs::open(
        parent,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .with_context(|| format!("cannot open the directory {}", parent.display()))?;
    let me = rustix::process::geteuid().as_raw();
    if let Some(why) = directory_refusal(&rustix::fs::fstat(&directory)?, me) {
        bail!("{}: {why}", parent.display());
    }
    let file = open_in(&directory, name.as_ref(), path)?;
    let stat = rustix::fs::fstat(&file)?;
    if let Some(why) = file_refusal(&stat, me, has_extended_acl(&file)?) {
        bail!("{}: {why}", path.display());
    }
    let mut text = String::new();
    std::fs::File::from(file)
        .read_to_string(&mut text)
        .with_context(|| format!("cannot read {}", path.display()))?;
    Ok(text)
}

/// `name` opened in `directory` for reading, never through a symbolic link.
fn open_in(directory: &OwnedFd, name: &Path, path: &Path) -> Result<OwnedFd> {
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NOCTTY | OFlags::CLOEXEC;
    match rustix::fs::openat(directory, name, flags, Mode::empty()) {
        Ok(file) => Ok(file),
        Err(rustix::io::Errno::LOOP) => bail!(
            "{} is a symbolic link: name the key file itself",
            path.display()
        ),
        Err(error) => Err(error).with_context(|| format!("cannot open {}", path.display())),
    }
}

/// The permission bits of `stat`'s mode.
// st_mode is a u32 on Linux and a u16 on macOS: the cast is needed on one and the same type on the other.
#[allow(clippy::unnecessary_cast)]
fn permissions(stat: &Stat) -> u32 {
    stat.st_mode as u32 & 0o7777
}

/// Why the directory a key is in may not hold one: owned by someone else, or writable by the group or others, who
/// could then put another file in the key's place.
fn directory_refusal(stat: &Stat, me: u32) -> Option<String> {
    let mode = permissions(stat);
    if stat.st_uid != me {
        return Some(format!(
            "the directory is owned by user {}, not by you ({me})",
            stat.st_uid
        ));
    }
    (mode & 0o022 != 0).then(|| {
        format!("the group or others can write the directory (mode {mode:o}): chmod go-w it")
    })
}

/// Why the opened file may not be read as a private key: not a regular file, owned by someone else, readable or
/// writable by the group or others, or given to more people by an extended ACL.
fn file_refusal(stat: &Stat, me: u32, has_acl: bool) -> Option<String> {
    let mode = permissions(stat);
    if FileType::from_raw_mode(stat.st_mode as _) != FileType::RegularFile {
        return Some("it is not a regular file".to_owned());
    }
    if stat.st_uid != me {
        return Some(format!(
            "it is owned by user {}, not by you ({me})",
            stat.st_uid
        ));
    }
    if mode & 0o077 != 0 {
        return Some(format!(
            "the group or others can read or write it (mode {mode:o}): make it yours alone with chmod 600"
        ));
    }
    has_acl.then(|| "it has an extended ACL that may give it to others: remove it (setfacl -b, or chmod -N on macOS)".to_owned())
}

/// Whether the open file has an access ACL beyond its mode: on Linux the `system.posix_acl_access` attribute, which
/// a file whose ACL is its mode does not have.
#[cfg(target_os = "linux")]
fn has_extended_acl(file: &impl AsFd) -> Result<bool> {
    match rustix::fs::fgetxattr(file, "system.posix_acl_access", &mut [0u8; 0][..]) {
        Ok(_) => Ok(true),
        Err(rustix::io::Errno::NODATA | rustix::io::Errno::NOTSUP) => Ok(false),
        Err(error) => Err(error).context("cannot read the file's ACL"),
    }
}

/// Whether the open file has an extended ACL: on macOS, an ACL of type `ACL_TYPE_EXTENDED` with an entry.
#[cfg(target_os = "macos")]
fn has_extended_acl(file: &impl AsFd) -> Result<bool> {
    use std::ffi::{c_int, c_void};
    use std::os::fd::AsRawFd;
    const ACL_TYPE_EXTENDED: c_int = 0x0000_0100;
    const ACL_FIRST_ENTRY: c_int = 0;
    unsafe extern "C" {
        fn acl_get_fd_np(fd: c_int, kind: c_int) -> *mut c_void;
        fn acl_get_entry(acl: *mut c_void, entry_id: c_int, entry: *mut *mut c_void) -> c_int;
        fn acl_free(object: *mut c_void) -> c_int;
    }
    // SAFETY: the descriptor is open for the call; an ACL the call returns is freed once, after its entry is read.
    unsafe {
        let acl = acl_get_fd_np(file.as_fd().as_raw_fd(), ACL_TYPE_EXTENDED);
        if acl.is_null() {
            return Ok(false);
        }
        let mut entry = std::ptr::null_mut();
        let has_entry = acl_get_entry(acl, ACL_FIRST_ENTRY, &mut entry) == 0;
        acl_free(acl);
        Ok(has_entry)
    }
}

#[cfg(test)]
mod tests {
    use super::{directory_refusal, file_refusal, read_private};
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    fn me() -> u32 {
        rustix::process::geteuid().as_raw()
    }

    fn stat_of(path: &Path) -> rustix::fs::Stat {
        rustix::fs::stat(path).unwrap()
    }

    fn chmod(path: &Path, mode: u32) {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    /// A directory of the user's own, mode 700, with `key` in it at mode 600.
    fn kept() -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        chmod(dir.path(), 0o700);
        let key = dir.path().join("agent.key");
        std::fs::write(&key, "the key\n").unwrap();
        chmod(&key, 0o600);
        (dir, key)
    }

    #[test]
    fn a_key_of_the_users_own_in_a_directory_of_their_own_is_read() {
        let (_dir, key) = kept();
        assert_eq!(read_private(&key).unwrap(), "the key\n");
    }

    #[test]
    fn a_key_the_group_or_others_can_read_or_write_is_refused() {
        let (_dir, key) = kept();
        for mode in [0o640, 0o604, 0o620, 0o602] {
            chmod(&key, mode);
            let said = read_private(&key).unwrap_err().to_string();
            assert!(said.contains("can read or write it"), "{mode:o}: {said}");
        }
    }

    #[test]
    fn a_symbolic_link_to_a_key_is_refused() {
        let (dir, key) = kept();
        let link = dir.path().join("link.key");
        std::os::unix::fs::symlink(&key, &link).unwrap();
        let said = read_private(&link).unwrap_err().to_string();
        assert!(said.contains("symbolic link"), "{said}");
    }

    #[test]
    fn what_is_not_a_regular_file_is_refused() {
        let (dir, _key) = kept();
        let inner = dir.path().join("inner");
        std::fs::create_dir(&inner).unwrap();
        chmod(&inner, 0o700);
        let said = read_private(&inner).unwrap_err().to_string();
        assert!(said.contains("not a regular file"), "{said}");
    }

    #[test]
    fn a_key_in_a_directory_the_group_or_others_can_write_is_refused() {
        let (dir, key) = kept();
        for mode in [0o720, 0o702, 0o770] {
            chmod(dir.path(), mode);
            let said = read_private(&key).unwrap_err().to_string();
            assert!(said.contains("can write the directory"), "{mode:o}: {said}");
        }
        chmod(dir.path(), 0o755);
        assert!(
            read_private(&key).is_ok(),
            "a directory others may read but not write"
        );
    }

    #[test]
    fn a_key_or_a_directory_another_user_owns_is_refused() {
        let (dir, key) = kept();
        let other = me().wrapping_add(1);
        let said = file_refusal(&stat_of(&key), other, false).unwrap();
        assert!(said.contains("owned by user"), "{said}");
        let said = directory_refusal(&stat_of(dir.path()), other).unwrap();
        assert!(said.contains("owned by user"), "{said}");
        assert_eq!(file_refusal(&stat_of(&key), me(), false), None);
        assert_eq!(directory_refusal(&stat_of(dir.path()), me()), None);
    }

    #[test]
    fn a_key_with_an_extended_acl_is_refused() {
        let (_dir, key) = kept();
        let said = file_refusal(&stat_of(&key), me(), true).unwrap();
        assert!(said.contains("extended ACL"), "{said}");
    }

    /// On Linux, where a file system that has ACLs lets the test set one: the check reads it from the open file.
    #[cfg(target_os = "linux")]
    #[test]
    fn an_acl_set_on_the_file_is_seen() {
        let (_dir, key) = kept();
        let file = std::fs::File::open(&key).unwrap();
        assert!(!super::has_extended_acl(&file).unwrap());
        // version 2, then user::rw-, user:<me>:r--, group::---, mask::---, other::---: the mode stays 600, and only
        // the ACL is there to refuse.
        let entry = |tag: u16, perm: u16, id: u32| {
            [
                tag.to_le_bytes().as_slice(),
                &perm.to_le_bytes(),
                &id.to_le_bytes(),
            ]
            .concat()
        };
        let acl = [
            2u32.to_le_bytes().to_vec(),
            entry(0x01, 6, u32::MAX),
            entry(0x02, 4, me()),
            entry(0x04, 0, u32::MAX),
            entry(0x10, 0, u32::MAX),
            entry(0x20, 0, u32::MAX),
        ]
        .concat();
        match rustix::fs::fsetxattr(
            &file,
            "system.posix_acl_access",
            &acl,
            rustix::fs::XattrFlags::empty(),
        ) {
            Ok(()) => {
                assert!(super::has_extended_acl(&file).unwrap());
                let said = read_private(&key).unwrap_err().to_string();
                assert!(said.contains("extended ACL"), "{said}");
            }
            Err(error) => {
                eprintln!("this file system takes no ACL ({error}); the refusal is tested above")
            }
        }
    }
}

#[cfg(all(test, target_os = "macos"))]
mod red_acl {
    /// macOS: a 0600 key of the user's own, in a 0700 directory of theirs, with an "everyone allow read" ACL set by
    /// chmod +a, is refused by read_private (the mode alone would pass it).
    #[test]
    fn a_real_acl_on_macos_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        let key = dir.path().join("acme-web-lead.key");
        std::fs::write(&key, "not-a-real-key\n").unwrap();
        std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert!(
            super::read_private(&key).is_ok(),
            "control: read without an ACL"
        );
        let set = std::process::Command::new("/bin/chmod")
            .args(["+a", "everyone allow read"])
            .arg(&key)
            .status()
            .unwrap();
        assert!(set.success());
        assert_eq!(
            std::fs::metadata(&key).unwrap().permissions().mode() & 0o777,
            0o600,
            "the mode is unchanged"
        );
        let said = format!("{:#}", super::read_private(&key).unwrap_err());
        assert!(said.contains("extended ACL"), "{said}");
    }
}
