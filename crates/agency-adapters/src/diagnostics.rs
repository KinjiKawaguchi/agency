//! The diagnostics the apps send, kept as `diagnostics/<yyyy-mm>.jsonl` of the data directory (docs/data.md): one JSON
//! line for each payload, written in one write so that a crash leaves at most one cut line, readable by the account
//! alone (mode 0600). A payload is kept while its span ended within the retention: a read skips the older ones, and the
//! first write after a start and the first of each UTC day rewrite every month file without them (and without any line
//! that cannot be read), removing a file that is left empty. The ids of the payloads kept are indexed in memory, for the
//! check that stores nothing twice.
use agency_core::ports::{Appended, DiagnosticStore, NotAppended};
use agency_core::Error;
use agency_proto::clock::{self, CalendarDate, Duration, OffsetDateTime};
use agency_proto::diagnostics::{
    payload_id, StoredDiagnostic, MOST_PAYLOADS_A_DAY, MOST_STORE_BYTES, RETENTION_DAYS,
};
use std::collections::HashSet;
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// How long a sender waits when the store is full: the cap of the bytes is eased only as old files go.
const FULL_RETRY_SECONDS: u64 = 86_400;

/// What the store knows without reading the files again; built from the files at the first use.
struct Index {
    /// The ids of the payloads kept.
    ids: HashSet<String>,
    /// The day the count is of, and the payloads received that day.
    today: (CalendarDate, usize),
}

pub struct FileDiagnostics {
    dir: PathBuf,
    index: Mutex<Option<Index>>,
}

impl FileDiagnostics {
    pub fn new(root: &Path) -> Self {
        Self {
            dir: root.join("diagnostics"),
            index: Mutex::new(None),
        }
    }

    fn month_files(&self) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| month_of(path).is_some())
            .collect();
        files.sort();
        files
    }

    /// Rewrites each month file with the payloads that ended within the retention, and removes one that is left empty.
    fn prune(&self, now: OffsetDateTime) {
        let oldest = now - Duration::days(RETENTION_DAYS);
        for path in self.month_files() {
            let _ = rewrite_kept(&path, oldest);
        }
    }

    fn bytes_kept(&self) -> u64 {
        self.month_files()
            .iter()
            .filter_map(|path| fs::metadata(path).ok())
            .map(|meta| meta.len())
            .sum()
    }

    fn lines(&self, now: OffsetDateTime) -> Vec<StoredDiagnostic> {
        let oldest = now - Duration::days(RETENTION_DAYS);
        self.month_files()
            .iter()
            .flat_map(|path| lines_of(path))
            .filter_map(|line| serde_json::from_str::<StoredDiagnostic>(&line).ok())
            .filter(|kept| ended_since(kept, oldest))
            .collect()
    }

    fn built(&self, now: OffsetDateTime) -> Index {
        let today = now.date();
        let mut index = Index {
            ids: HashSet::new(),
            today: (today, 0),
        };
        for kept in self.lines(now) {
            if clock::parse(&kept.received_at).map(OffsetDateTime::date) == Some(today) {
                index.today.1 += 1;
            }
            index.ids.insert(payload_id(&kept.payload));
        }
        index
    }

    fn write_line(&self, line: &str, at: OffsetDateTime) -> Result<(), Error> {
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true).mode(0o700);
        builder.create(&self.dir).map_err(failed)?;
        let path = self.dir.join(format!(
            "{:04}-{:02}.jsonl",
            at.year(),
            u8::from(at.month())
        ));
        let mut file = fs::OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .mode(0o600)
            .open(path)
            .map_err(failed)?;
        // A line a crash cut short has no end: this one starts on a line of its own, or neither could be read.
        let starts_a_line = ends_a_line(&mut file).map_err(failed)?;
        let text = if starts_a_line {
            line.to_owned()
        } else {
            format!("\n{line}")
        };
        file.write_all(text.as_bytes()).map_err(failed)
    }
}

/// Whether the file is empty or ends with a line break.
fn ends_a_line(file: &mut fs::File) -> std::io::Result<bool> {
    let length = file.metadata()?.len();
    if length == 0 {
        return Ok(true);
    }
    file.seek(SeekFrom::Start(length - 1))?;
    let mut last = [0u8; 1];
    file.read_exact(&mut last)?;
    Ok(last[0] == b'\n')
}

fn failed(error: std::io::Error) -> Error {
    Error::internal(format!("the diagnostics could not be kept: {error}"))
}

/// The year and month of a file named `<yyyy-mm>.jsonl`.
fn month_of(path: &Path) -> Option<(i32, u8)> {
    let name = path.file_name()?.to_str()?.strip_suffix(".jsonl")?;
    let (year, month) = name.split_once('-')?;
    let month: u8 = month
        .parse()
        .ok()
        .filter(|month| (1..=12).contains(month))?;
    Some((year.parse().ok()?, month))
}

/// Whether the span of the payload ended at `oldest` or later.
fn ended_since(kept: &StoredDiagnostic, oldest: OffsetDateTime) -> bool {
    clock::parse(&kept.payload.to).is_some_and(|to| to >= oldest)
}

/// The lines of a file, whatever bytes a crash left in it: a line cut inside a character is a line that does not parse.
fn lines_of(path: &Path) -> Vec<String> {
    let bytes = fs::read(path).unwrap_or_default();
    String::from_utf8_lossy(&bytes)
        .lines()
        .map(str::to_owned)
        .collect()
}

/// Writes the file again with the lines that parse and ended since `oldest`, or removes it when none is left. A file
/// that already holds only those is not touched.
fn rewrite_kept(path: &Path, oldest: OffsetDateTime) -> std::io::Result<()> {
    let all = lines_of(path);
    let kept: Vec<&String> = all
        .iter()
        .filter(|line| {
            serde_json::from_str::<StoredDiagnostic>(line)
                .is_ok_and(|one| ended_since(&one, oldest))
        })
        .collect();
    if kept.is_empty() {
        return fs::remove_file(path);
    }
    if kept.len() == all.len() {
        return Ok(());
    }
    let temporary = path.with_extension("jsonl.tmp");
    let text: String = kept.iter().map(|line| format!("{line}\n")).collect();
    let mut file = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .mode(0o600)
        .open(&temporary)?;
    file.write_all(text.as_bytes())?;
    fs::rename(temporary, path)
}

fn seconds_to_next_day(now: OffsetDateTime) -> u64 {
    let tomorrow = now.date() + Duration::days(1);
    let next = tomorrow.midnight().assume_utc();
    u64::try_from((next - now).whole_seconds())
        .unwrap_or(1)
        .max(1)
}

impl DiagnosticStore for FileDiagnostics {
    fn append(
        &self,
        now: OffsetDateTime,
        batch: Vec<StoredDiagnostic>,
    ) -> Result<Appended, NotAppended> {
        let mut guard = self
            .index
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard
            .as_ref()
            .is_none_or(|index| index.today.0 != now.date())
        {
            self.prune(now);
            *guard = Some(self.built(now));
        }
        let index = guard.as_mut().expect("the index was just built");
        let asked = batch.len();
        let mut seen = std::collections::HashSet::new();
        let fresh: Vec<(String, String, StoredDiagnostic)> = batch
            .into_iter()
            .filter_map(|kept| {
                let id = payload_id(&kept.payload);
                let is_new = !index.ids.contains(&id) && seen.insert(id.clone());
                let mut line = serde_json::to_string(&kept).ok()?;
                line.push('\n');
                is_new.then_some((id, line, kept))
            })
            .collect();
        let appended = Appended {
            accepted: fresh.len() as u64,
            duplicates: (asked - fresh.len()) as u64,
        };
        if fresh.is_empty() {
            return Ok(appended);
        }
        if index.today.1 + fresh.len() > MOST_PAYLOADS_A_DAY {
            return Err(NotAppended::Full {
                retry_after_seconds: seconds_to_next_day(now),
            });
        }
        let new_bytes: u64 = fresh.iter().map(|(_, line, _)| line.len() as u64).sum();
        if self.bytes_kept() + new_bytes > MOST_STORE_BYTES {
            return Err(NotAppended::Full {
                retry_after_seconds: FULL_RETRY_SECONDS,
            });
        }
        for (id, line, _) in &fresh {
            self.write_line(line, now).map_err(NotAppended::Failed)?;
            index.ids.insert(id.clone());
            index.today.1 += 1;
        }
        Ok(appended)
    }

    fn last(&self, now: OffsetDateTime, count: usize) -> Vec<StoredDiagnostic> {
        let all = self.lines(now);
        let from = all.len().saturating_sub(count);
        all[from..].to_vec()
    }
}
