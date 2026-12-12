//! The archive an org's files move into when its root's node forgets it (`agency org-forget`):
//! `archive/<name>/orgs/`, with the same names the files had in `orgs/`. The node reads nothing in `archive/`.
use super::{io_error, write_json, DataDir};
use agency_core::Result;
use agency_proto::Id;
use std::fs;
use std::path::{Path, PathBuf};

impl DataDir {
    /// Moves `org`'s files into the archive `name` and answers the archive's folder. The definition moves last, under
    /// the cache's lock, so the org is listed until the very end and a run that stops on the way can be run again.
    pub(super) fn archive_org_files(&self, org: &Id, name: &str) -> Result<String> {
        let archive = self.dir("archive").join(name);
        let into = archive.join("orgs");
        fs::create_dir_all(&into).map_err(|error| io_error(&into, error))?;
        let orgs = self.dir("orgs");
        for file in [format!("{org}.history"), format!("{org}.unit-marks.json")] {
            move_if_there(&orgs.join(&file), &into.join(&file))?;
        }
        let definition = format!("{org}.json");
        self.1.write(org, || {
            move_if_there(&orgs.join(&definition), &into.join(&definition))
        })?;
        self.drop_suspensions(org)?;
        sync_folder(&orgs)?;
        sync_folder(&into)?;
        Ok(archive.display().to_string())
    }

    /// Drops the suspensions of `org`'s unit keys, which name units of an org the node no longer has.
    fn drop_suspensions(&self, org: &Id) -> Result<()> {
        let path = self.0.join("suspended-unit-keys.json");
        let all: std::collections::BTreeMap<Id, Vec<Id>> =
            crate::strict_read::read_one_strict(&path)?.unwrap_or_default();
        if !all.contains_key(org) {
            return Ok(());
        }
        let rest: std::collections::BTreeMap<_, _> =
            all.into_iter().filter(|(one, _)| one != org).collect();
        write_json(&path, &rest)
    }
}

/// Renames `from` to `to`, or does nothing when `from` is not there. An archive that holds `to` already is never
/// written over.
fn move_if_there(from: &Path, to: &Path) -> Result<()> {
    if fs::symlink_metadata(from).is_err() {
        return Ok(());
    }
    if fs::symlink_metadata(to).is_ok() {
        return Err(io_error(to, "is in the archive already"));
    }
    fs::rename(from, to).map_err(|error| io_error(from, error))
}

fn sync_folder(dir: &PathBuf) -> Result<()> {
    fs::File::open(dir)
        .and_then(|folder| folder.sync_all())
        .map_err(|error| io_error(dir, error))
}

#[cfg(test)]
mod tests {
    use crate::files::DataDir;
    use agency_core::ports::OrgStore;
    use agency_proto::Id;
    use std::fs;

    #[test]
    fn the_org_s_files_move_into_the_archive_and_another_org_s_stay() {
        let root = tempfile::tempdir().unwrap();
        let orgs = root.path().join("orgs");
        fs::create_dir_all(orgs.join("acme.history")).unwrap();
        fs::write(orgs.join("acme.history/000001.json"), "{}").unwrap();
        fs::write(orgs.join("acme.json"), "{}").unwrap();
        fs::write(orgs.join("acme.unit-marks.json"), "[]").unwrap();
        fs::write(orgs.join("acmeco.json"), "{}").unwrap();
        fs::write(
            root.path().join("suspended-unit-keys.json"),
            r#"{"acme":["ops"],"acmeco":["web"]}"#,
        )
        .unwrap();
        let data = DataDir::new(root.path().to_owned());
        let acme = Id::parse("acme").unwrap();

        let archive = data.archive_org(&acme, "20261212T120000Z-acme").unwrap();

        let kept = root.path().join("archive/20261212T120000Z-acme/orgs");
        assert_eq!(
            archive,
            root.path()
                .join("archive/20261212T120000Z-acme")
                .display()
                .to_string()
        );
        for file in [
            "acme.json",
            "acme.unit-marks.json",
            "acme.history/000001.json",
        ] {
            assert!(kept.join(file).exists(), "{file} is in the archive");
            assert!(!orgs.join(file).exists(), "{file} left orgs/");
        }
        assert!(orgs.join("acmeco.json").exists(), "another org stays");
        assert!(data.load_org(&acme).unwrap().is_none());
        let suspended = fs::read_to_string(root.path().join("suspended-unit-keys.json")).unwrap();
        assert!(
            !suspended.contains("\"acme\"") && suspended.contains("acmeco"),
            "{suspended}"
        );
    }

    #[test]
    fn an_archive_that_holds_the_file_already_is_never_written_over() {
        let root = tempfile::tempdir().unwrap();
        let orgs = root.path().join("orgs");
        fs::create_dir_all(&orgs).unwrap();
        fs::write(orgs.join("acme.json"), "new").unwrap();
        let kept = root.path().join("archive/a/orgs");
        fs::create_dir_all(&kept).unwrap();
        fs::write(kept.join("acme.json"), "old").unwrap();
        let data = DataDir::new(root.path().to_owned());

        assert!(data.archive_org(&Id::parse("acme").unwrap(), "a").is_err());
        assert_eq!(fs::read_to_string(kept.join("acme.json")).unwrap(), "old");
        assert_eq!(
            fs::read_to_string(orgs.join("acme.json")).unwrap(),
            "new",
            "the org stays"
        );
    }
}
