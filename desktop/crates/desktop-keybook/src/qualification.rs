//! The machine's qualification record on disk (P16 of #2138): `qualification.json` in the app's directory, written by the
//! qualification run and read by the app before it opens or makes a key. It holds no secret.
use crate::file::{make_dir, open_for_write, replace};
use desktop_decide::{QualificationRecords, Record};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::path::PathBuf;

const RECORD: &str = "qualification.json";
const TEMPORARY: &str = "qualification.json.tmp";
/// The most a record may be: a run writes about two kibibytes, and a file above this is not read.
const MOST_BYTES: u64 = 64 * 1024;

/// The record in the app's directory `dir`.
#[derive(Clone, Debug)]
pub struct FileQualification {
    dir: PathBuf,
}

impl FileQualification {
    /// The record in `dir`. Nothing is opened or written here.
    #[must_use]
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// Writes `record` in the place of the one that is there, in one step, whether it passed or not: a run that failed
    /// takes the place of an earlier one that passed.
    pub fn save(&self, record: &Record) -> io::Result<()> {
        make_dir(&self.dir)?;
        let temporary = self.dir.join(TEMPORARY);
        match fs::remove_file(&temporary) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let mut file = open_for_write(&temporary, true)?;
        file.write_all(record.to_json().as_bytes())?;
        file.sync_all()?;
        drop(file);
        replace(&temporary, &self.dir.join(RECORD), &self.dir)
    }
}

impl QualificationRecords for FileQualification {
    /// The record, or none when there is no file, it cannot be read, it is too large, or it is not a record.
    fn load(&mut self) -> Option<Record> {
        let mut text = Vec::new();
        File::open(self.dir.join(RECORD))
            .ok()?
            .take(MOST_BYTES + 1)
            .read_to_end(&mut text)
            .ok()?;
        if u64::try_from(text.len()).ok()? > MOST_BYTES {
            return None;
        }
        serde_json::from_slice(&text).ok()
    }
}
