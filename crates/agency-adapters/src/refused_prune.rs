//! Removing the refused parcels that have been kept long enough (`docs/data.md`): the files of `refused/`, and nothing else.
//! A refused parcel holds the text of a decision, so how long it stays is bounded. Its age is the time its file was written,
//! which is the moment it was refused, so the parcel's own format carries no extra time and a parcel refused before this
//! existed is aged the same way.
use crate::files::{io_error, DataDir};
use agency_core::error::Result;
use agency_proto::clock::{self, Duration};
use std::fs;
use std::time::SystemTime;

const REFUSED: &str = "refused";
const EXTENSION: &str = ".json";

impl DataDir {
    /// Deletes the parcels of `refused/` that were written more than `keep_days` days before `now`: one written exactly
    /// `keep_days` days before is kept. Only regular `*.json` files directly in `refused/` are touched; a link, a folder
    /// or any other file there stays, and nothing outside `refused/` is read. Every file is tried; the first failure is
    /// the error. Nothing is too old when `now` is not a time.
    pub(crate) fn prune_refused_parcels(&self, keep_days: u32, now: &str) -> Result<()> {
        let Some(now) = clock::parse(now) else {
            return Ok(());
        };
        let oldest_kept = SystemTime::from(now - Duration::days(i64::from(keep_days)));
        let dir = self.root().join(REFUSED);
        let Ok(entries) = fs::read_dir(&dir) else {
            return Ok(());
        };
        let mut first_failure = Ok(());
        for entry in entries.flatten() {
            let path = entry.path();
            let is_parcel = entry.file_name().to_string_lossy().ends_with(EXTENSION);
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            let is_old = meta.modified().is_ok_and(|written| written < oldest_kept);
            if is_parcel && meta.is_file() && is_old {
                if let Err(error) = fs::remove_file(&path) {
                    first_failure = first_failure.and(Err(io_error(&path, error)));
                }
            }
        }
        first_failure
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::path::Path;
    use std::time::Duration as Span;

    const NOW: &str = "2026-12-06T12:00:00Z";
    const DAY: u64 = 24 * 3600;

    fn at_age(path: &Path, age: Span) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "{}").unwrap();
        let now = SystemTime::from(clock::parse(NOW).unwrap());
        File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(now - age)
            .unwrap();
    }

    fn data() -> (tempfile::TempDir, DataDir) {
        let dir = tempfile::tempdir().unwrap();
        let data = DataDir::new(dir.path().join("node"));
        (dir, data)
    }

    #[test]
    fn a_parcel_just_inside_30_days_stays_and_one_just_past_goes() {
        let (dir, data) = data();
        let refused = dir.path().join("node").join(REFUSED);
        at_age(&refused.join("inside.json"), Span::from_secs(30 * DAY - 1));
        at_age(&refused.join("exactly.json"), Span::from_secs(30 * DAY));
        at_age(&refused.join("past.json"), Span::from_secs(30 * DAY + 1));
        at_age(&refused.join("ancient.json"), Span::from_secs(400 * DAY));
        at_age(&refused.join("new.json"), Span::from_secs(0));

        data.prune_refused_parcels(30, NOW).unwrap();

        let left = |name: &str| refused.join(name).exists();
        assert!(left("inside.json"), "a second inside the limit");
        assert!(
            left("exactly.json"),
            "exactly the limit is kept: older than it goes"
        );
        assert!(!left("past.json"), "a second past the limit");
        assert!(!left("ancient.json"));
        assert!(left("new.json"));
    }

    #[test]
    fn the_limit_is_the_days_it_is_given() {
        let (dir, data) = data();
        let refused = dir.path().join("node").join(REFUSED);
        at_age(&refused.join("a.json"), Span::from_secs(8 * DAY));
        data.prune_refused_parcels(30, NOW).unwrap();
        assert!(refused.join("a.json").exists());
        data.prune_refused_parcels(7, NOW).unwrap();
        assert!(!refused.join("a.json").exists());
    }

    #[test]
    fn only_the_parcels_of_refused_go() {
        let (dir, data) = data();
        let root = dir.path().join("node");
        let old = Span::from_secs(400 * DAY);
        at_age(&root.join(REFUSED).join("p.json"), old);
        at_age(&root.join(REFUSED).join("notes.txt"), old);
        at_age(&root.join(REFUSED).join("p.json.tmp"), old);
        at_age(&root.join(REFUSED).join("folder").join("q.json"), old);
        at_age(&root.join("outbox").join("waiting.json"), old);
        at_age(&root.join("decisions").join("log.json"), old);
        at_age(
            &root.join("audit").join("acme").join("2020-01-01.jsonl"),
            old,
        );
        let folder = root.join(REFUSED).join("folder.json");
        fs::create_dir_all(&folder).unwrap();
        File::open(&folder)
            .unwrap()
            .set_modified(SystemTime::from(clock::parse(NOW).unwrap()) - old)
            .unwrap();
        let elsewhere = dir.path().join("elsewhere.json");
        at_age(&elsewhere, old);
        std::os::unix::fs::symlink(&elsewhere, root.join(REFUSED).join("link.json")).unwrap();

        data.prune_refused_parcels(30, NOW).unwrap();

        let stays = |path: &Path| path.symlink_metadata().is_ok();
        assert!(
            !stays(&root.join(REFUSED).join("p.json")),
            "the parcel goes"
        );
        for kept in [
            root.join(REFUSED).join("notes.txt"),
            root.join(REFUSED).join("p.json.tmp"),
            root.join(REFUSED).join("folder").join("q.json"),
            root.join(REFUSED).join("link.json"),
            folder,
            elsewhere,
            root.join("outbox").join("waiting.json"),
            root.join("decisions").join("log.json"),
            root.join("audit").join("acme").join("2020-01-01.jsonl"),
        ] {
            assert!(stays(&kept), "{} stays", kept.display());
        }
    }

    #[test]
    fn a_missing_folder_and_a_time_that_is_not_one_are_no_error_and_no_deletion() {
        let (dir, data) = data();
        data.prune_refused_parcels(30, NOW).unwrap();
        let refused = dir.path().join("node").join(REFUSED);
        at_age(&refused.join("p.json"), Span::from_secs(400 * DAY));
        data.prune_refused_parcels(30, "not a time").unwrap();
        assert!(refused.join("p.json").exists());
    }

    #[test]
    fn a_parcel_that_cannot_be_deleted_is_the_error() {
        use std::os::unix::fs::PermissionsExt;
        let (dir, data) = data();
        let refused = dir.path().join("node").join(REFUSED);
        at_age(&refused.join("a.json"), Span::from_secs(400 * DAY));
        fs::set_permissions(&refused, fs::Permissions::from_mode(0o500)).unwrap();
        let is_root = fs::write(refused.join("probe"), "").is_ok();
        let result = data.prune_refused_parcels(30, NOW);
        fs::set_permissions(&refused, fs::Permissions::from_mode(0o700)).unwrap();
        if !is_root {
            assert!(result.is_err());
            assert!(refused.join("a.json").exists());
        }
    }
}
