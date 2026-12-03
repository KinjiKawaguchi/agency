//! A plugin's working directory, `plugins/<id>` in the node's data directory: made by the node for the account alone
//! (`0700`), and refused when something else is in its place (a symlink, a file). The node never reads or serves
//! what a command leaves in it.
use agency_proto::Id;
use std::fs;
use std::io;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// `<plugins>/<id>`, made if it is not there, as a directory of the account's alone. `plugins` is the directory the
/// switches are kept in too, and is the account's alone as well.
pub(super) fn working_dir(plugins: &Path, plugin: &Id) -> io::Result<PathBuf> {
    own_dir(plugins)?;
    let dir = plugins.join(plugin.as_str());
    own_dir(&dir)?;
    Ok(dir)
}

/// Makes `dir` (`0700`) or takes the one there if it is a directory, never a symlink to one, and sets its mode.
fn own_dir(dir: &Path) -> io::Result<()> {
    match fs::symlink_metadata(dir) {
        Ok(found) if found.file_type().is_dir() => {}
        Ok(_) => return Err(io::Error::other("not a directory of its own")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            fs::DirBuilder::new().mode(0o700).create(dir)?;
        }
        Err(error) => return Err(error),
    }
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn the_directory_is_made_for_the_account_alone() {
        let root = tempfile::tempdir().unwrap();
        let plugins = root.path().join("plugins");
        let id = Id::parse("uptime").unwrap();
        let dir = working_dir(&plugins, &id).unwrap();
        assert_eq!(dir, plugins.join("uptime"));
        assert_eq!(mode(&plugins), 0o700);
        assert_eq!(mode(&dir), 0o700);
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        working_dir(&plugins, &id).unwrap();
        assert_eq!(mode(&dir), 0o700, "a wider mode is narrowed again");
    }

    #[test]
    fn a_symlink_or_a_file_in_its_place_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let plugins = root.path().join("plugins");
        let elsewhere = root.path().join("elsewhere");
        fs::create_dir_all(&elsewhere).unwrap();
        fs::create_dir_all(&plugins).unwrap();
        std::os::unix::fs::symlink(&elsewhere, plugins.join("uptime")).unwrap();
        assert!(working_dir(&plugins, &Id::parse("uptime").unwrap()).is_err());
        fs::write(plugins.join("deps"), "").unwrap();
        assert!(working_dir(&plugins, &Id::parse("deps").unwrap()).is_err());
        let linked = root.path().join("linked");
        std::os::unix::fs::symlink(&elsewhere, &linked).unwrap();
        assert!(
            working_dir(&linked, &Id::parse("uptime").unwrap()).is_err(),
            "the plugins directory itself is never a symlink"
        );
    }
}
