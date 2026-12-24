//! The app's key book on disk (P15 of #2138): which pair has which key, under which name, and the keys a new one replaced. It
//! holds no secret: a record has a name the provider knows the key by, the public key and a fact, so what an edit can do is
//! point a pair at the wrong key, and the loader takes a file only for a book the app could have written (`KeyBook::restore`:
//! each name is the pair's own name of its generation).
//!
//! `FileKeyBook` is the `BookStore` of the app: read whole, and written only when it is still what the writer read.
//! - Every read and every write holds an exclusive lock on `keys.lock` (the operating system's: `flock` or `LockFileEx`),
//!   which the system releases when a process dies, so a writer that is killed leaves no lock behind. A reader opens, reads
//!   and closes the book under the lock, so on Windows no rename meets a handle that another process holds.
//! - A write re-reads the book under the lock and compares it with the book the writer read (`expected`): any other book
//!   is `Changed`, and nothing is written. Otherwise it removes a leftover `keys.json.tmp`, writes a new one (created new, owner
//!   only on Unix), flushes it to the disk, and replaces `keys.json` with it in one step; on Unix the directory is flushed
//!   too, and on Windows the replacement is `MoveFileExW` with `MOVEFILE_WRITE_THROUGH`.
//! - A book that cannot be read is `Failed` and never an empty book: an empty book would let the app act as if no key existed.
//!   Only a missing file is empty. The file has a version, no field the app does not know, and a size cap.
//!
//! `FileQualification` keeps the record of the machine's qualification run, which the app reads before it opens a key.
//!
//! `FileKeptStore` keeps the signed envelopes with no final answer, one file for each, with the same care for who
//! reads them.
mod directory;
mod file;
mod kept;
mod qualification;

pub use directory::{app_directory_in, app_directory_of_this_machine};
pub use file::FileKeyBook;
pub use kept::FileKeptStore;
pub use qualification::FileQualification;
