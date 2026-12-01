//! The readings of a source's 7-day window that the node's collector took, kept so that the rate of its use can be
//! told: `usage/<id>.readings`, a line of JSON for each read, oldest first. The usage file says where a source
//! stands; this says how fast it got there.
//!
//! The file keeps the last [`KEPT`] and is written in one step, so a reader sees the old file or the new one. A line
//! that does not read is left out: the file is the node's own, and a damaged line is no reason to lose the rest.
use super::usage_file;
use agency_core::ports::UsageReading;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::Timestamp;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// How long a reading is kept: a full week of the window and a day of the one before it.
pub const KEPT: Duration = Duration::days(8);

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    at: Timestamp,
    seven_day: u32,
    resets_at: Timestamp,
}

impl From<Line> for UsageReading {
    fn from(line: Line) -> Self {
        Self {
            at: line.at,
            seven_day: line.seven_day,
            resets_at: line.resets_at,
        }
    }
}

/// The readings in the file at `path`, oldest first; none when there is no file.
pub fn read(path: &Path) -> Vec<UsageReading> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return vec![];
    };
    text.lines()
        .filter_map(|line| serde_json::from_str::<Line>(line).ok())
        .map(UsageReading::from)
        .collect()
}

/// Adds `reading` to the file at `path` and drops what is older than [`KEPT`] at `now`.
pub fn append(path: &Path, reading: UsageReading, now: OffsetDateTime) -> std::io::Result<()> {
    let oldest = now - KEPT;
    let mut kept: Vec<UsageReading> = read(path)
        .into_iter()
        .filter(|old| clock::parse(old.at.as_str()).is_some_and(|at| at >= oldest))
        .collect();
    kept.push(reading);
    let mut text = String::new();
    for reading in kept {
        let line = Line {
            at: reading.at,
            seven_day: reading.seven_day,
            resets_at: reading.resets_at,
        };
        text.push_str(&serde_json::to_string(&line).map_err(std::io::Error::other)?);
        text.push('\n');
    }
    usage_file::write_text(path, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(at: &str, used: u32) -> UsageReading {
        UsageReading {
            at: Timestamp::parse(at).unwrap(),
            seven_day: used,
            resets_at: Timestamp::parse("2026-11-27T00:00:00Z").unwrap(),
        }
    }

    fn now(text: &str) -> OffsetDateTime {
        clock::parse(text).unwrap()
    }

    #[test]
    fn keeps_each_reading_in_order_and_drops_what_is_older_than_eight_days() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("usage").join("a.readings");
        assert!(read(&path).is_empty(), "no file, no readings");
        append(
            &path,
            reading("2026-11-15T12:00:00Z", 1),
            now("2026-11-15T12:00:00Z"),
        )
        .unwrap();
        append(
            &path,
            reading("2026-11-20T12:00:00Z", 2),
            now("2026-11-20T12:00:00Z"),
        )
        .unwrap();
        append(
            &path,
            reading("2026-11-23T13:00:00Z", 3),
            now("2026-11-23T13:00:00Z"),
        )
        .unwrap();
        let used: Vec<u32> = read(&path).iter().map(|one| one.seven_day).collect();
        assert_eq!(used, [2, 3], "the first is 8 days and an hour old");
        append(
            &path,
            reading("2026-11-28T12:00:00Z", 4),
            now("2026-11-28T12:00:00Z"),
        )
        .unwrap();
        let used: Vec<u32> = read(&path).iter().map(|one| one.seven_day).collect();
        assert_eq!(used, [2, 3, 4], "at 8 days exactly, a reading stays");
        append(
            &path,
            reading("2026-11-28T12:05:00Z", 5),
            now("2026-11-28T12:05:00Z"),
        )
        .unwrap();
        let used: Vec<u32> = read(&path).iter().map(|one| one.seven_day).collect();
        assert_eq!(used, [3, 4, 5]);
    }

    #[test]
    fn a_line_that_does_not_read_is_left_out_and_nothing_else_is() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.readings");
        let good =
            r#"{"at":"2026-11-24T11:00:00Z","sevenDay":5,"resetsAt":"2026-11-27T00:00:00Z"}"#;
        std::fs::write(&path, format!("not json\n{good}\n{{\"at\":3}}\n")).unwrap();
        assert_eq!(read(&path).len(), 1);
        append(
            &path,
            reading("2026-11-24T12:00:00Z", 6),
            now("2026-11-24T12:00:00Z"),
        )
        .unwrap();
        let used: Vec<u32> = read(&path).iter().map(|one| one.seven_day).collect();
        assert_eq!(used, [5, 6]);
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.lines().count(), 2, "the damaged lines are gone");
    }
}
