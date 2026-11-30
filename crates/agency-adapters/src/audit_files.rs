//! Where a team's node keeps the lasting record of the decisions it applied (`docs/data.md`): one file for each day
//! of each team, `audit/<org>/<team>/<YYYY-MM-DD>.jsonl`, one line for each decision. A line is only appended, and a
//! day that is too old is deleted whole, so no line is ever edited. Only this account can read it: the directories
//! are 0700 and the files 0600. No log line holds a line of it.
use crate::files::{io_error, DataDir};
use agency_core::error::Result;
use agency_core::ports::AuditStore;
use agency_proto::applied_decisions::AppliedDecision;
use agency_proto::clock::{self, Duration};
use agency_proto::Id;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

const AUDIT: &str = "audit";
const EXTENSION: &str = ".jsonl";

/// A day's file name without its extension (`2026-11-24`), or nothing for a name that is not one.
fn day_of(name: &str) -> Option<&str> {
    let day = name.strip_suffix(EXTENSION)?;
    let shape = day.len() == 10
        && day.bytes().enumerate().all(|(index, byte)| match index {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    shape.then_some(day)
}

impl DataDir {
    fn audit_dir(&self, org: &Id, team: &Id) -> PathBuf {
        self.root()
            .join(AUDIT)
            .join(org.as_str())
            .join(team.as_str())
    }

    /// The team's day files, oldest first, by day.
    fn audit_days(dir: &Path) -> Vec<(String, PathBuf)> {
        let Ok(entries) = fs::read_dir(dir) else {
            return vec![];
        };
        let mut days: Vec<(String, PathBuf)> = entries
            .filter_map(|entry| entry.ok())
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                day_of(&name).map(|day| (day.to_owned(), entry.path()))
            })
            .collect();
        days.sort();
        days
    }

    fn make_private_dirs(&self, dir: &Path) -> Result<()> {
        let mut path = self.root().to_owned();
        for part in dir.strip_prefix(self.root()).into_iter().flatten() {
            path.push(part);
            if !path.is_dir() {
                fs::create_dir(&path).map_err(|error| io_error(&path, error))?;
            }
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700))
                .map_err(|error| io_error(&path, error))?;
        }
        Ok(())
    }
}

impl AuditStore for DataDir {
    fn append_applied(
        &self,
        org: &Id,
        team: &Id,
        line: &AppliedDecision,
        keep_days: u32,
        now: &str,
    ) -> Result<()> {
        let dir = self.audit_dir(org, team);
        let applied = clock::parse(&line.applied_at)
            .ok_or_else(|| agency_core::Error::internal("the time a decision was applied"))?;
        self.make_private_dirs(&dir)?;
        let path = dir.join(format!("{}{EXTENSION}", applied.date()));
        let text = serde_json::to_string(line).map_err(|error| io_error(&path, error))?;
        fs::OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .open(&path)
            .and_then(|mut file| {
                file.write_all(text.as_bytes())?;
                file.write_all(b"\n")?;
                file.sync_all()
            })
            .map_err(|error| io_error(&path, error))?;
        // A day that cannot be deleted now is deleted by the next line or the daily pass; the line just written is
        // kept either way.
        let _ = drop_days_before(oldest_kept_day(now, keep_days), &dir);
        Ok(())
    }

    fn applied_lines(
        &self,
        org: &Id,
        team: &Id,
        keep_days: u32,
        now: &str,
    ) -> Vec<AppliedDecision> {
        let oldest = oldest_kept_day(now, keep_days);
        Self::audit_days(&self.audit_dir(org, team))
            .into_iter()
            .filter(|(day, _)| is_kept(day, &oldest))
            .filter_map(|(_, path)| fs::read_to_string(path).ok())
            .flat_map(|text| {
                text.lines()
                    .filter_map(|line| serde_json::from_str(line).ok())
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn prune_applied(&self, keep_days: u32, now: &str) -> Result<()> {
        let oldest = oldest_kept_day(now, keep_days);
        let mut first_failure = Ok(());
        for team_dir in team_dirs(&self.root().join(AUDIT)) {
            if let Err(error) = drop_days_before(oldest.clone(), &team_dir) {
                first_failure = first_failure.and(Err(error));
            }
        }
        first_failure
    }
}

/// The oldest day (`2026-11-24`) still kept: a day is kept while it is within `keep_days` days of today. Nothing is
/// too old when `now` is not a time.
fn oldest_kept_day(now: &str, keep_days: u32) -> Option<String> {
    let today = clock::parse(now)?;
    Some(
        (today - Duration::days(i64::from(keep_days)))
            .date()
            .to_string(),
    )
}

fn is_kept(day: &str, oldest: &Option<String>) -> bool {
    oldest.as_deref().is_none_or(|oldest| day >= oldest)
}

/// Deletes the day files of `dir` older than `oldest`, whole, never editing one. Every file is tried; the first
/// failure is returned.
fn drop_days_before(oldest: Option<String>, dir: &Path) -> Result<()> {
    let mut first_failure = Ok(());
    for (day, path) in DataDir::audit_days(dir) {
        if is_kept(&day, &oldest) {
            continue;
        }
        if let Err(error) = fs::remove_file(&path) {
            first_failure = first_failure.and(Err(io_error(&path, error)));
        }
    }
    first_failure
}

/// Every `<org>/<team>` directory under the record's root. A link is not followed, so a prune never leaves it.
fn team_dirs(root: &Path) -> Vec<PathBuf> {
    let subdirs = |dir: &Path| -> Vec<PathBuf> {
        fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .map(|entry| entry.path())
            .collect()
    };
    subdirs(root)
        .iter()
        .flat_map(|org_dir| subdirs(org_dir))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_file_named_for_a_day_is_a_day() {
        assert_eq!(day_of("2026-11-24.jsonl"), Some("2026-11-24"));
        for name in [
            "2026-11-24",
            "2026-11-24.json",
            "x.jsonl",
            "2026-1-24.jsonl",
            "2026_11_24.jsonl",
            "2026-11-2a.jsonl",
            ".jsonl",
            "2026-11-24.jsonl.tmp",
        ] {
            assert_eq!(day_of(name), None, "{name}");
        }
    }

    fn write(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "{}\n").unwrap();
    }

    #[test]
    fn a_pass_reaches_every_team_on_the_disk_and_follows_no_link_out_of_the_record() {
        let dir = tempfile::tempdir().unwrap();
        let data = DataDir::new(dir.path().join("node"));
        let record = dir.path().join("node").join(AUDIT);
        let elsewhere = dir.path().join("elsewhere");
        write(&record.join("acme").join("app").join("2020-01-01.jsonl"));
        write(&record.join("acme").join("web").join("2020-01-01.jsonl"));
        write(&record.join("zeta").join("ops").join("2026-11-24.jsonl"));
        write(&record.join("acme").join("web").join("notes.jsonl"));
        write(&elsewhere.join("2020-01-01.jsonl"));
        std::os::unix::fs::symlink(&elsewhere, record.join("acme").join("out")).unwrap();

        data.prune_applied(30, "2026-11-30T00:00:00Z").unwrap();

        let left = |org: &str, team: &str| DataDir::audit_days(&record.join(org).join(team)).len();
        assert_eq!(left("acme", "app"), 0);
        assert_eq!(left("acme", "web"), 0);
        assert_eq!(left("zeta", "ops"), 1, "a day within keepDays stays");
        assert!(
            record.join("acme/web/notes.jsonl").exists(),
            "not a day's file"
        );
        assert!(
            elsewhere.join("2020-01-01.jsonl").exists(),
            "a link is not followed"
        );
    }

    /// A directory named for a day: the one thing `remove_file` refuses whoever runs the test, root included.
    fn undeletable_day(record: &Path, org: &str, team: &str) {
        fs::create_dir_all(record.join(org).join(team).join("2020-01-01.jsonl")).unwrap();
    }

    #[test]
    fn a_pass_that_cannot_delete_a_day_tries_the_others_and_returns_the_error() {
        let dir = tempfile::tempdir().unwrap();
        let data = DataDir::new(dir.path().join("node"));
        let record = dir.path().join("node").join(AUDIT);
        undeletable_day(&record, "acme", "app");
        write(&record.join("acme").join("web").join("2020-01-01.jsonl"));
        write(&record.join("acme").join("zed").join("2020-01-01.jsonl"));

        let result = data.prune_applied(30, "2026-11-30T00:00:00Z");

        assert!(
            result.is_err(),
            "the day that could not be deleted is the error"
        );
        for team in ["web", "zed"] {
            assert!(
                !record
                    .join("acme")
                    .join(team)
                    .join("2020-01-01.jsonl")
                    .exists(),
                "{team}'s day is deleted all the same, whichever side of the failure it is on"
            );
        }
    }
}
