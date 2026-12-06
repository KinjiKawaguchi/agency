//! Putting a file in place so that a power loss leaves either the old file or the whole new one: the new contents are
//! written to a file next to it and synced, the file is renamed over the old one, and the folder is synced so that the
//! rename itself is not lost.
use crate::files::{io_error, temp_path};
use agency_core::Result;
use std::fs;
use std::path::Path;

/// What is being made durable when a sync is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Synced {
    /// The new file's contents, before it is put in place.
    File,
    /// The folder that holds the file, after the rename.
    Folder,
}

/// Writes `text` to `path` through a file next to it. `sync` makes what it is given durable; it is called with the new
/// file before the rename and with the folder after it.
pub(crate) fn write_in_place(
    path: &Path,
    text: &str,
    sync: &mut dyn FnMut(&fs::File, Synced) -> std::io::Result<()>,
) -> Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io_error(path, "no parent directory"))?;
    fs::create_dir_all(dir).map_err(|error| io_error(dir, error))?;
    let tmp = temp_path(path);
    let written = fs::write(&tmp, text)
        .and_then(|()| fs::File::open(&tmp))
        .and_then(|file| sync(&file, Synced::File));
    written.map_err(|error| io_error(&tmp, error))?;
    fs::rename(&tmp, path).map_err(|error| io_error(path, error))?;
    fs::File::open(dir)
        .and_then(|folder| sync(&folder, Synced::Folder))
        .map_err(|error| io_error(dir, error))
}

/// `write_in_place` with the operating system's sync.
pub(crate) fn write_synced(path: &Path, text: &str) -> Result<()> {
    write_in_place(path, text, &mut |file, _| file.sync_all())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_synced_before_it_is_put_in_place_and_the_folder_after() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("a.json");
        fs::write(&path, "old").unwrap();
        let mut steps = vec![];
        write_in_place(&path, "new", &mut |_, what| {
            let kept = fs::read_to_string(&path).unwrap();
            steps.push((what, kept));
            Ok(())
        })
        .unwrap();
        assert_eq!(
            steps,
            [(Synced::File, "old".to_owned()), (Synced::Folder, "new".to_owned())],
            "the contents are synced while the old file is still in place, the folder once the new one is"
        );
    }

    #[test]
    fn a_file_that_cannot_be_synced_is_not_put_in_place() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("a.json");
        fs::write(&path, "old").unwrap();
        let failed = write_in_place(&path, "new", &mut |_, _| {
            Err(std::io::Error::other("no space"))
        });
        assert!(failed.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "old");
    }

    #[test]
    fn the_operating_systems_sync_leaves_the_whole_new_file() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("dir").join("a.json");
        write_synced(&path, "new").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
    }
}
