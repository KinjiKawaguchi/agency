use desktop_decide::{BookFailure, BookStore, KeyBook, StoredKey, StoredPair};
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

/// The version of the file. A file of another version is not read.
const VERSION: u32 = 1;
/// The most a book file may be: a few hundred kibibytes hold a very large book, and a file above it is not read.
const MOST_BYTES: u64 = 512 * 1024;
const BOOK: &str = "keys.json";
const TEMPORARY: &str = "keys.json.tmp";
const LOCK: &str = "keys.lock";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OnDisk {
    version: u32,
    pairs: Vec<PairOnDisk>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PairOnDisk {
    node: String,
    account: String,
    mark: u32,
    current: Option<KeyOnDisk>,
    retired: Vec<KeyOnDisk>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct KeyOnDisk {
    reference: String,
    public: String,
    is_generated_in_provider: bool,
    generation: u32,
}

impl From<&StoredKey> for KeyOnDisk {
    fn from(key: &StoredKey) -> Self {
        Self {
            reference: key.reference.clone(),
            public: key.public.clone(),
            is_generated_in_provider: key.is_generated_in_provider,
            generation: key.generation,
        }
    }
}

impl From<KeyOnDisk> for StoredKey {
    fn from(key: KeyOnDisk) -> Self {
        Self {
            reference: key.reference,
            public: key.public,
            is_generated_in_provider: key.is_generated_in_provider,
            generation: key.generation,
        }
    }
}

fn on_disk(book: &KeyBook) -> OnDisk {
    OnDisk {
        version: VERSION,
        pairs: book
            .snapshot()
            .iter()
            .map(|pair| PairOnDisk {
                node: pair.node.clone(),
                account: pair.account.clone(),
                mark: pair.mark,
                current: pair.current.as_ref().map(KeyOnDisk::from),
                retired: pair.retired.iter().map(KeyOnDisk::from).collect(),
            })
            .collect(),
    }
}

fn book_of(file: OnDisk) -> Result<KeyBook, BookFailure> {
    if file.version != VERSION {
        return Err(BookFailure::Failed);
    }
    let pairs: Vec<StoredPair> = file
        .pairs
        .into_iter()
        .map(|pair| StoredPair {
            node: pair.node,
            account: pair.account,
            mark: pair.mark,
            current: pair.current.map(StoredKey::from),
            retired: pair.retired.into_iter().map(StoredKey::from).collect(),
        })
        .collect();
    KeyBook::restore(&pairs).map_err(|_| BookFailure::Failed)
}

/// The book in a folder of its own: `keys.json`, the lock `keys.lock`, and the name a write is made under.
#[derive(Clone, Debug)]
pub struct FileKeyBook {
    dir: PathBuf,
}

impl FileKeyBook {
    /// The book in `dir`. Nothing is opened or written here: the folder is made (owner only on Unix) at the first read or
    /// write, so an app that builds the book and never asks for a key leaves nothing on the disk.
    #[must_use]
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// Runs `step` holding the exclusive lock of the book, in its folder, which is made when it is not there. The lock is the
    /// operating system's and goes when the file does.
    fn locked<T>(
        &self,
        step: impl FnOnce(&Path) -> Result<T, BookFailure>,
    ) -> Result<T, BookFailure> {
        make_dir(&self.dir).map_err(|_| BookFailure::Failed)?;
        let lock = open_for_write(&self.dir.join(LOCK), false).map_err(|_| BookFailure::Failed)?;
        lock.lock().map_err(|_| BookFailure::Failed)?;
        step(&self.dir)
    }
}

impl BookStore for FileKeyBook {
    fn load(&mut self) -> Result<KeyBook, BookFailure> {
        self.locked(read_book)
    }

    fn swap(&mut self, expected: &KeyBook, new: &KeyBook) -> Result<(), BookFailure> {
        self.locked(|dir| {
            if read_book(dir)? != *expected {
                return Err(BookFailure::Changed);
            }
            write_book(dir, new)
        })
    }
}

/// The book in `dir`, read whole, closed before it is returned. Only a missing file is the empty book: a file that cannot be
/// read, is too large, is not the app's JSON, has another version or a field the app does not know, or does not describe a
/// book the app could have written, is `Failed`.
fn read_book(dir: &Path) -> Result<KeyBook, BookFailure> {
    let mut file = match File::open(dir.join(BOOK)) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(KeyBook::default()),
        Err(_) => return Err(BookFailure::Failed),
    };
    let mut text = Vec::new();
    Read::take(&mut file, MOST_BYTES + 1)
        .read_to_end(&mut text)
        .map_err(|_| BookFailure::Failed)?;
    drop(file);
    if !u64::try_from(text.len()).is_ok_and(|length| length <= MOST_BYTES) {
        return Err(BookFailure::Failed);
    }
    let parsed: OnDisk = serde_json::from_slice(&text).map_err(|_| BookFailure::Failed)?;
    book_of(parsed)
}

/// `book` written under the lock: a leftover temporary name is removed first, the new one is written, flushed and put in the place
/// of the book in one step, so a book that is read is the old one or the new one and never a part of either.
fn write_book(dir: &Path, book: &KeyBook) -> Result<(), BookFailure> {
    let temporary = dir.join(TEMPORARY);
    match fs::remove_file(&temporary) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(_) => return Err(BookFailure::Failed),
    }
    let text = serde_json::to_vec_pretty(&on_disk(book)).map_err(|_| BookFailure::Failed)?;
    let mut file = open_for_write(&temporary, true).map_err(|_| BookFailure::Failed)?;
    file.write_all(&text).map_err(|_| BookFailure::Failed)?;
    file.sync_all().map_err(|_| BookFailure::Failed)?;
    drop(file);
    replace(&temporary, &dir.join(BOOK), dir).map_err(|_| BookFailure::Failed)
}

#[cfg(unix)]
pub(crate) fn make_dir(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
}

#[cfg(not(unix))]
pub(crate) fn make_dir(dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dir)
}

/// A file opened for writing: owner only on Unix, never one that is there already when `create_new` (a temporary name that
/// was removed first), and an existing one is kept (the lock file).
#[cfg(unix)]
pub(crate) fn open_for_write(path: &Path, create_new: bool) -> std::io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut options = OpenOptions::new();
    options.write(true).mode(0o600);
    if create_new {
        options.create_new(true);
    } else {
        options.create(true).truncate(false);
    }
    options.open(path)
}

#[cfg(not(unix))]
pub(crate) fn open_for_write(path: &Path, create_new: bool) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true);
    if create_new {
        options.create_new(true);
    } else {
        options.create(true).truncate(false);
    }
    options.open(path)
}

/// Puts `from` in the place of `to`: the rename, then the directory flushed, so the new name is on the disk.
#[cfg(unix)]
pub(crate) fn replace(from: &Path, to: &Path, dir: &Path) -> std::io::Result<()> {
    fs::rename(from, to)?;
    File::open(dir)?.sync_all()
}

/// Puts `from` in the place of `to` in one step that is on the disk when it returns: `MoveFileExW` replaces the file and writes
/// through. There is no directory to flush on Windows.
#[cfg(windows)]
pub(crate) fn replace(from: &Path, to: &Path, _dir: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    let wide = |path: &Path| -> Vec<u16> { path.as_os_str().encode_wide().chain([0]).collect() };
    let (from, to) = (wide(from), wide(to));
    // SAFETY: both are NUL-terminated wide strings that live through the call.
    let done = unsafe {
        MoveFileExW(
            from.as_ptr(),
            to.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if done == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}
