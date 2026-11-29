//! Sequencer keys (agency#684) kept in files: `<config>/agency/sequencer-keys/<org>/<fingerprint>.key`, in the same
//! form as the root keys' files and in a directory of their own, so a sequencer key is never read as a root key and the
//! other way round. The mark path is their only reader, and signs with them without asking anyone. They are never in
//! the data directory, so no export or backup of it carries them.
//!
//! A file keeps other OS users out, not another program of the same OS user. So it is the default only on Linux;
//! elsewhere a key is made in a file only when `AGENCY_SEQUENCER_KEYS_IN_FILES=1` says so (the macOS keychain item is
//! agency#884).
use crate::root_keys::FileRootKeys;
use agency_core::ports::{RootKeys, SequencerKeys};
use agency_proto::{Id, PublicKey};
use std::path::PathBuf;

/// The setting that allows the file store where it is not the default.
pub const IN_FILES_SETTING: &str = "AGENCY_SEQUENCER_KEYS_IN_FILES";

pub struct FileSequencerKeys {
    keys: FileRootKeys,
    is_creating_allowed: bool,
}

impl FileSequencerKeys {
    /// Keys under `dir`; `is_creating_allowed` says whether a new key may be made there.
    pub fn new(dir: impl Into<PathBuf>, is_creating_allowed: bool) -> Self {
        Self {
            keys: FileRootKeys::new(dir),
            is_creating_allowed,
        }
    }

    /// Keys next to the root keys' directory, made there by default on Linux only.
    pub fn at_default_dir() -> Self {
        let is_creating_allowed = cfg!(target_os = "linux")
            || std::env::var_os(IN_FILES_SETTING).is_some_and(|value| value == "1");
        let keys = match FileRootKeys::default_dir() {
            Ok(dir) => FileRootKeys::new(dir.with_file_name("sequencer-keys")),
            Err(_) => FileRootKeys::at_default_dir(),
        };
        Self {
            keys,
            is_creating_allowed,
        }
    }
}

impl SequencerKeys for FileSequencerKeys {
    fn create(&self, org: &Id) -> Result<PublicKey, String> {
        if !self.is_creating_allowed {
            return Err(format!(
                "on this system a sequencer key is not kept in a file by default, since any program of your OS user \
                 could read it; set {IN_FILES_SETTING}=1 for the node to keep it in a file all the same"
            ));
        }
        RootKeys::create(&self.keys, org)
    }

    fn holds(&self, org: &Id, key: &PublicKey) -> bool {
        RootKeys::holds(&self.keys, org, key)
    }

    fn sign(&self, org: &Id, key: &PublicKey, message: &[u8]) -> Result<String, String> {
        Ok(self.keys.read(org, key)?.sign(message))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_made_only_where_files_are_allowed() {
        let dir = std::env::temp_dir().join(format!("agency-sequencer-{}", std::process::id()));
        let org = Id::parse("acme").unwrap();
        let refused = FileSequencerKeys::new(&dir, false)
            .create(&org)
            .unwrap_err();
        assert!(refused.contains(IN_FILES_SETTING), "{refused}");
        let keys = FileSequencerKeys::new(&dir, true);
        let public = keys.create(&org).unwrap();
        assert!(keys.holds(&org, &public));
        let signature = keys.sign(&org, &public, b"mark").unwrap();
        assert!(public.verify(b"mark", &signature));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
