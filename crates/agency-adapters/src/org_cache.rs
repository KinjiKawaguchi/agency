//! The org definitions the node read, kept parsed in memory (agency#1082). Every read of a team checks the org's
//! definition, and parsing the whole file for each read was most of a pass's CPU at a few thousand teams in one org.
//!
//! A copy is kept with what tells one written file from another: a write puts a whole new file in place (`write_json`
//! renames it there), so the file's id changes with every write, and its size and time with most. A file written by
//! another process (a command of the CLI while the node serves) is therefore read again, as is any file whose id,
//! size or time is not the one the copy was read from.
use crate::files::read_json;
use agency_proto::org::SignedOrg;
use agency_proto::Id;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

/// What a definition's file was when it was read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FileKey {
    device: u64,
    id: u64,
    len: u64,
    modified: Option<SystemTime>,
}

#[cfg(unix)]
fn key_of(path: &Path) -> Option<FileKey> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(path).ok()?;
    Some(FileKey {
        device: meta.dev(),
        id: meta.ino(),
        len: meta.len(),
        modified: meta.modified().ok(),
    })
}

/// Elsewhere a file has no id to tell a new one by, so nothing is kept.
#[cfg(not(unix))]
fn key_of(_path: &Path) -> Option<FileKey> {
    None
}

/// The parsed definition of each org, with the file it was read from.
#[derive(Debug, Default)]
pub struct OrgCache(Mutex<HashMap<Id, (FileKey, Arc<SignedOrg>)>>);

impl OrgCache {
    /// The definition of `org` in `path`: the kept copy while the file is the one it was read from, else read again.
    pub fn load(&self, org: &Id, path: &Path) -> Option<Arc<SignedOrg>> {
        let Some(key) = key_of(path) else {
            self.kept().remove(org);
            return read_json(path).map(Arc::new);
        };
        if let Some((kept_key, doc)) = self.kept().get(org) {
            if *kept_key == key {
                return Some(doc.clone());
            }
        }
        // The file is read after its key: one replaced in between is newer than the key, so the next load reads it
        // again, and a copy is never older than the file its key names.
        let doc: Arc<SignedOrg> = Arc::new(read_json(path)?);
        self.kept().insert(org.clone(), (key, doc.clone()));
        Some(doc)
    }

    fn kept(&self) -> std::sync::MutexGuard<'_, HashMap<Id, (FileKey, Arc<SignedOrg>)>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::write_json;
    use agency_proto::org::{OrgDefinition, Root};
    use agency_proto::{AccountKey, Kind, Signed};

    fn version(label: &str) -> SignedOrg {
        let key = AccountKey::from_seed([7; 32]);
        let account = Id::parse("alice").unwrap();
        let body = OrgDefinition::new(
            Id::parse("acme").unwrap(),
            label.into(),
            Root::new(account.clone(), key.public()),
            "2026-11-30T00:00:00Z".into(),
        );
        Signed::sign(Kind::Org, body, account, &key).unwrap()
    }

    #[test]
    fn a_file_written_again_is_read_again_even_at_the_same_size_and_time() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("acme.json");
        let org = Id::parse("acme").unwrap();
        let cache = OrgCache::default();
        write_json(&path, &version("Acme one")).unwrap();
        let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
        let first = cache.load(&org, &path).unwrap();
        assert_eq!(first.body.label, "Acme one");
        assert!(
            Arc::ptr_eq(&first, &cache.load(&org, &path).unwrap()),
            "the same file is not parsed again"
        );

        write_json(&path, &version("Acme two")).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        assert_eq!(
            cache.load(&org, &path).unwrap().body.label,
            "Acme two",
            "a new file in place, of the same size and time as the old one"
        );
    }

    #[test]
    fn a_file_that_is_gone_or_unreadable_is_no_definition() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("acme.json");
        let org = Id::parse("acme").unwrap();
        let cache = OrgCache::default();
        write_json(&path, &version("Acme")).unwrap();
        assert!(cache.load(&org, &path).is_some());
        std::fs::remove_file(&path).unwrap();
        assert!(cache.load(&org, &path).is_none());
        std::fs::write(&path, "not a definition").unwrap();
        assert!(cache.load(&org, &path).is_none());
    }
}
