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
        // A day is kept while it is within `keep_days` days of today; the older ones go whole, never edited.
        let Some(today) = clock::parse(now) else {
            return Ok(());
        };
        let oldest = (today - Duration::days(i64::from(keep_days)))
            .date()
            .to_string();
        for (day, old) in Self::audit_days(&dir) {
            if day < oldest {
                // A day that cannot be deleted now is deleted with the next line; the line just written is kept either way.
                let _ = fs::remove_file(&old);
            }
        }
        Ok(())
    }

    fn applied_lines(&self, org: &Id, team: &Id) -> Vec<AppliedDecision> {
        Self::audit_days(&self.audit_dir(org, team))
            .into_iter()
            .filter_map(|(_, path)| fs::read_to_string(path).ok())
            .flat_map(|text| {
                text.lines()
                    .filter_map(|line| serde_json::from_str(line).ok())
                    .collect::<Vec<_>>()
            })
            .collect()
    }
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
}
