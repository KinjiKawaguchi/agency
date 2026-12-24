//! The qualification record of this machine, as the app reads it before it holds any key (`docs/desktop-signing.md`,
//! "The record on the machine").
//!
//! `qualify` accepts a key on the facts the provider reports. Whether the provider really asks the person at every
//! signature is shown only by a qualification run on the machine, so the app also needs that run's record:
//! `QualifiedMachine` is made here alone, from a record in which every check there is passed, and the platform's key store
//! is made for the app only from one.
//!
//! What is assumed: the file is what the run on this machine wrote. It is kept in the person's folder that does not follow
//! them to other machines, and a person who writes the file by hand is not kept from it.
use crate::qualification::{Record, write_record};
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

const FOLDER: &str = "Agency";
const FILE_NAME: &str = "qualification.json";

/// A machine whose qualification is recorded. Only `read_machine_record` makes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QualifiedMachine(());

/// Why the machine's record lets nothing be signed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotQualified {
    /// No qualification run left a record on this machine.
    NoRecord,
    /// There is a record that cannot be read, or that is not one.
    Unreadable,
    /// The record is about another key provider than the one the app would use.
    AnotherProvider,
    /// A check of the record did not pass, or is not in it.
    NotPassed,
}

/// Where a machine's record is kept on Windows: `%LOCALAPPDATA%\Agency\qualification.json`. `%APPDATA%`, where the app's
/// other files are, follows a person to other machines, which the record says nothing about. None where the environment
/// names no such folder.
pub fn machine_record_path(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let local = var("LOCALAPPDATA").filter(|value| !value.is_empty())?;
    Some(PathBuf::from(local).join(FOLDER).join(FILE_NAME))
}

/// Reads the record at `path`, and accepts the machine only when every check passed for the provider named `provider`.
pub fn read_machine_record(path: &Path, provider: &str) -> Result<QualifiedMachine, NotQualified> {
    let text = std::fs::read_to_string(path).map_err(|failure| match failure.kind() {
        io::ErrorKind::NotFound => NotQualified::NoRecord,
        _ => NotQualified::Unreadable,
    })?;
    let record: Record = serde_json::from_str(&text).map_err(|_| NotQualified::Unreadable)?;
    if record.versions.provider != provider {
        return Err(NotQualified::AnotherProvider);
    }
    if !record.is_qualified() {
        return Err(NotQualified::NotPassed);
    }
    Ok(QualifiedMachine(()))
}

/// Removes the machine's record: a run that starts takes the earlier one away, so that a run that is stopped or cannot
/// finish leaves a machine that is not qualified.
pub fn forget_machine_record(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(failure) if failure.kind() != io::ErrorKind::NotFound => Err(failure),
        _ => Ok(()),
    }
}

/// Keeps `record` as the machine's, whatever it found.
pub fn keep_machine_record(path: &Path, record: &Record) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    write_record(path, record)
}
