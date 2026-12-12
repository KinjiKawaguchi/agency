//! Root keys kept in files, apart from the data directory: `<dir>/<org>/<fingerprint>.key`, the seed in
//! base64, readable by the owner's OS user only (directories 0700, files 0600). A secret is read only to
//! sign, never at start. This keeps a root key out of copies of the data directory and out of reach of
//! other OS users; a process of the same OS user can still read it (the macOS keychain adapter, with
//! the owner's presence, is what keeps such a process from signing).
//!
//! A key may instead be kept under a passphrase (`root_key_seal`): its file is then sealed, the passphrase is asked at
//! each signing, and a process that cannot type it cannot sign. Nothing asks unless a key was made with one.
use crate::root_key_seal::{self, Passphrase};
use agency_core::ports::{RootKeys, RootSigner};
use agency_proto::{AccountKey, Id, PublicKey};
use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use zeroize::Zeroizing;

/// How many times a wrong passphrase is asked again for one signing.
const TRIES: u8 = 3;

/// Where a passphrase comes from: a person at a terminal. Nothing else may answer, so an adapter for a process that
/// has no one to ask refuses.
pub trait Passphrases: Send + Sync {
    /// The passphrase to keep a root key made now for `org` under, asked for twice and compared; `None` when the key
    /// is to have none (the default).
    fn for_new_key(&self, org: &Id) -> Result<Option<Passphrase>, String>;
    /// The passphrase of `org`'s key file, `attempt` of `TRIES`. A refusal to ask is an error.
    fn to_open(&self, org: &Id, attempt: u8) -> Result<Passphrase, String>;
}

/// Root keys in files under one directory. The directory may be unknown (no absolute config or home
/// directory): the node still starts, holds no root key, and making or using one answers why.
pub struct FileRootKeys {
    dir: Result<PathBuf, String>,
    passphrases: Option<Arc<dyn Passphrases>>,
}

impl FileRootKeys {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: Ok(dir.into()),
            passphrases: None,
        }
    }

    /// Where a passphrase is asked, for a key that has one. Without it, a sealed key file is refused with that said,
    /// and every key made has none.
    pub fn asking(mut self, passphrases: Arc<dyn Passphrases>) -> Self {
        self.passphrases = Some(passphrases);
        self
    }

    /// Keys under `default_dir()`, or none at all when it is unknown.
    pub fn at_default_dir() -> Self {
        Self {
            dir: Self::default_dir(),
            passphrases: None,
        }
    }

    /// `$XDG_CONFIG_HOME/agency/root-keys`, else `~/.config/agency/root-keys`. Refused when neither
    /// is set to an absolute path, so a root key is never written relative to wherever the node runs.
    pub fn default_dir() -> Result<PathBuf, String> {
        dir_from(
            std::env::var_os("XDG_CONFIG_HOME"),
            std::env::var_os("HOME"),
        )
    }

    fn path(&self, org: &Id, key: &PublicKey) -> Result<PathBuf, String> {
        let dir = self.dir.as_ref().map_err(Clone::clone)?;
        Ok(dir
            .join(org.as_str())
            .join(format!("{}.key", key.fingerprint())))
    }

    /// Moves the file of `key` into `<dir>-archive/<name>/`, next to the store and never in it, so no org's folder
    /// can be taken for the archive and nothing signs from it. The file moves as it is, sealed or not.
    pub(crate) fn archive_file(
        &self,
        org: &Id,
        key: &PublicKey,
        name: &str,
    ) -> Result<String, String> {
        let from = self.path(org, key)?;
        let dir = self.dir.as_ref().map_err(Clone::clone)?;
        let mut archive_dir = dir.clone().into_os_string();
        archive_dir.push("-archive");
        let into = PathBuf::from(archive_dir).join(name);
        let to = into.join(format!("{}.key", key.fingerprint()));
        if !from.is_file() {
            return Err(format!("{} is not there", from.display()));
        }
        if to.exists() {
            return Err(format!("{} is in the archive already", to.display()));
        }
        private_dir(&into)?;
        fs::rename(&from, &to)
            .map_err(|error| format!("cannot move {}: {error}", from.display()))?;
        let org_dir = dir.join(org.as_str());
        for folder in [&into, &org_dir] {
            fs::File::open(folder)
                .and_then(|one| one.sync_all())
                .map_err(|error| format!("cannot sync {}: {error}", folder.display()))?;
        }
        // The org's folder goes when it is empty; one that still holds another key stays.
        let _ = fs::remove_dir(&org_dir);
        Ok(to.display().to_string())
    }

    pub(crate) fn read(&self, org: &Id, key: &PublicKey) -> Result<AccountKey, String> {
        let path = self.path(org, key)?;
        let text = fs::read_to_string(&path).map_err(|_| {
            format!(
                "no root key of {org} with fingerprint {}",
                key.fingerprint()
            )
        })?;
        let secret = if root_key_seal::is_sealed(&text) {
            self.unseal(org, key, &text, &path)?
        } else {
            AccountKey::from_encoded(text.trim())
                .ok_or_else(|| format!("{} is not a root key", path.display()))?
        };
        if &secret.public() != key {
            return Err(format!("{} holds another key", path.display()));
        }
        Ok(secret)
    }

    /// The key a sealed file keeps, with the passphrase a person types: asked again after a wrong one, `TRIES` times in
    /// all. Without anyone to ask, or after the last wrong one, nothing is signed and the reason holds no secret.
    fn unseal(
        &self,
        org: &Id,
        key: &PublicKey,
        text: &str,
        path: &Path,
    ) -> Result<AccountKey, String> {
        let Some(passphrases) = &self.passphrases else {
            return Err(format!(
                "{} is kept under a passphrase, and nothing here can ask for it",
                path.display()
            ));
        };
        let mut last = root_key_seal::WRONG_OR_DAMAGED.to_owned();
        for attempt in 1..=TRIES {
            let passphrase = passphrases.to_open(org, attempt)?;
            match root_key_seal::open(text, &passphrase, org.as_str(), &key.fingerprint()) {
                Ok(seed) => {
                    let seed = std::str::from_utf8(&seed)
                        .map_err(|_| format!("{} is not a root key", path.display()))?;
                    return AccountKey::from_encoded(seed.trim())
                        .ok_or_else(|| format!("{} is not a root key", path.display()));
                }
                Err(reason) if reason == root_key_seal::WRONG_OR_DAMAGED => last = reason,
                Err(reason) => return Err(reason),
            }
        }
        Err(last)
    }

    /// Whether the key's file is kept under a passphrase.
    fn is_sealed(&self, org: &Id, key: &PublicKey) -> bool {
        self.path(org, key)
            .ok()
            .and_then(|path| fs::read_to_string(path).ok())
            .is_some_and(|text| root_key_seal::is_sealed(&text))
    }
}

#[cfg(test)]
impl FileRootKeys {
    /// The key a sealed file keeps, opened with `words`, for a test that checks the file does not hold it.
    fn read_for_test(&self, org: &Id, key: &PublicKey, words: &str) -> AccountKey {
        let text = fs::read_to_string(self.path(org, key).unwrap()).unwrap();
        let seed = root_key_seal::open(
            &text,
            &Passphrase::new(words.into()),
            org.as_str(),
            &key.fingerprint(),
        )
        .unwrap();
        AccountKey::from_encoded(std::str::from_utf8(&seed).unwrap().trim()).unwrap()
    }
}

/// The root keys' directory from `XDG_CONFIG_HOME` and `HOME`, of which only absolute paths count.
fn dir_from(
    xdg_config_home: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
) -> Result<PathBuf, String> {
    config_dir_from(xdg_config_home, home, "root-keys")
}

/// `$XDG_CONFIG_HOME/agency/<name>`, else `~/.config/agency/<name>`: where the keys that stay out of the data
/// directory are kept (root keys, an agent's key). Refused when neither is set to an absolute path, so a key is never
/// written relative to wherever the command runs.
pub fn config_dir(name: &str) -> Result<PathBuf, String> {
    config_dir_from(
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
        name,
    )
}

fn config_dir_from(
    xdg_config_home: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
    name: &str,
) -> Result<PathBuf, String> {
    let absolute = |value: Option<std::ffi::OsString>| {
        value.map(PathBuf::from).filter(|path| path.is_absolute())
    };
    let config = absolute(xdg_config_home)
        .or_else(|| absolute(home).map(|home| home.join(".config")))
        .ok_or_else(|| {
            format!("neither XDG_CONFIG_HOME nor HOME is an absolute path, so there is no place for {name}")
        })?;
    Ok(config.join("agency").join(name))
}

fn private_dir(path: &Path) -> Result<(), String> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .map_err(|error| format!("cannot make {}: {error}", path.display()))
}

impl RootKeys for FileRootKeys {
    fn create(&self, org: &Id) -> Result<PublicKey, String> {
        let secret = AccountKey::generate();
        let public = secret.public();
        let path = self.path(org, &public)?;
        // Asked before anything is written: a person who gives up leaves no file.
        let passphrase = match &self.passphrases {
            Some(passphrases) => passphrases.for_new_key(org)?,
            None => None,
        };
        let seed = Zeroizing::new(secret.encoded());
        let text: Zeroizing<String> = match passphrase {
            Some(passphrase) => Zeroizing::new(root_key_seal::seal(
                seed.as_bytes(),
                &passphrase,
                org.as_str(),
                &public.fingerprint(),
            )?),
            None => {
                let mut plain = Zeroizing::new(String::with_capacity(seed.len() + 1));
                plain.push_str(&seed);
                plain.push('\n');
                plain
            }
        };
        if let Some(parent) = path.parent() {
            private_dir(parent)?;
        }
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
        file.write_all(text.as_bytes())
            .and_then(|()| file.sync_all())
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
        // The key must survive a power loss before anything is signed with it: after a rotation, peers
        // may hold a version that names it, and it is then the org's only authority.
        if let Some(parent) = path.parent() {
            fs::File::open(parent)
                .and_then(|dir| dir.sync_all())
                .map_err(|error| format!("cannot sync {}: {error}", parent.display()))?;
        }
        Ok(public)
    }

    fn holds(&self, org: &Id, key: &PublicKey) -> bool {
        self.path(org, key).is_ok_and(|path| path.is_file())
    }

    fn sign(
        &self,
        org: &Id,
        key: &PublicKey,
        message: &[u8],
        _purpose: &str,
    ) -> Result<String, String> {
        Ok(self.read(org, key)?.sign(message))
    }

    fn asks_for(&self, org: &Id, key: &PublicKey) -> bool {
        self.is_sealed(org, key)
    }

    /// Asks for the passphrase once for the whole run, as a keychain asks for presence once: several versions in a
    /// row, one question.
    fn with_signer(
        &self,
        org: &Id,
        key: &PublicKey,
        _purpose: &str,
        work: &mut dyn FnMut(&RootSigner) -> Result<(), String>,
    ) -> Result<(), String> {
        let secret = self.read(org, key)?;
        let signer = |message: &[u8]| Ok(secret.sign(message));
        work(&signer)
    }

    fn forget(&self, org: &Id, key: &PublicKey) -> Result<(), String> {
        let path = self.path(org, key)?;
        match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("cannot remove {}: {error}", path.display())),
        }
    }

    fn archive(&self, org: &Id, key: &PublicKey, name: &str) -> Result<String, String> {
        self.archive_file(org, key, name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    use std::sync::Mutex;

    /// Answers like a person at a terminal who types what the test says, and counts every question.
    #[derive(Default)]
    struct Scripted {
        /// What the new key is kept under; none means a key with none.
        new_key: Mutex<Option<String>>,
        /// What the person types at each question about an existing key, in order; then nothing more can be typed.
        typed: Mutex<Vec<String>>,
        asked_new: Mutex<usize>,
        asked_open: Mutex<usize>,
        /// Whether the person gives up at every question.
        gives_up: Mutex<bool>,
    }

    impl Scripted {
        fn keeping_new_keys_under(words: &str) -> Arc<Self> {
            let scripted = Scripted::default();
            *scripted.new_key.lock().unwrap() = Some(words.to_owned());
            Arc::new(scripted)
        }

        fn typing(self: &Arc<Self>, answers: &[&str]) {
            *self.typed.lock().unwrap() =
                answers.iter().rev().map(|one| (*one).to_owned()).collect();
        }

        fn asked(&self) -> (usize, usize) {
            (
                *self.asked_new.lock().unwrap(),
                *self.asked_open.lock().unwrap(),
            )
        }
    }

    impl Passphrases for Scripted {
        fn for_new_key(&self, _org: &Id) -> Result<Option<Passphrase>, String> {
            *self.asked_new.lock().unwrap() += 1;
            if *self.gives_up.lock().unwrap() {
                return Err("no terminal".into());
            }
            Ok(self.new_key.lock().unwrap().clone().map(Passphrase::new))
        }

        fn to_open(&self, _org: &Id, _attempt: u8) -> Result<Passphrase, String> {
            *self.asked_open.lock().unwrap() += 1;
            if *self.gives_up.lock().unwrap() {
                return Err("no terminal".into());
            }
            self.typed
                .lock()
                .unwrap()
                .pop()
                .map(Passphrase::new)
                .ok_or_else(|| "nothing more was typed".to_owned())
        }
    }

    const WORDS: &str = "correct horse battery staple";

    fn sealed_keys(dir: &Path) -> (FileRootKeys, Arc<Scripted>, Id, PublicKey) {
        let prompt = Scripted::keeping_new_keys_under(WORDS);
        let keys = FileRootKeys::new(dir.join("root-keys")).asking(prompt.clone());
        let org = Id::parse("acme").unwrap();
        let public = keys.create(&org).unwrap();
        (keys, prompt, org, public)
    }

    #[test]
    fn a_key_made_with_a_passphrase_is_a_sealed_file_that_holds_neither_the_passphrase_nor_the_seed(
    ) {
        let dir = tempfile::tempdir().unwrap();
        let (keys, prompt, org, public) = sealed_keys(dir.path());
        assert_eq!(prompt.asked(), (1, 0), "asked once, when the key was made");
        assert!(keys.holds(&org, &public) && keys.asks_for(&org, &public));
        let path = keys.path(&org, &public).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(root_key_seal::is_sealed(&text), "{text}");
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let seed = keys.read_for_test(&org, &public, WORDS).encoded();
        assert!(!text.contains(&seed) && !text.contains("horse"), "{text}");
        // Nothing else was written under the directory but that file.
        let mut written = vec![];
        let mut pending = vec![dir.path().to_path_buf()];
        while let Some(next) = pending.pop() {
            for entry in fs::read_dir(&next).unwrap().flatten() {
                match entry.metadata().unwrap().is_dir() {
                    true => pending.push(entry.path()),
                    false => written.push(entry.path()),
                }
            }
        }
        assert_eq!(written, vec![path]);
    }

    #[test]
    fn an_archived_key_moves_next_to_the_store_and_signs_no_more() {
        let dir = tempfile::tempdir().unwrap();
        let keys = FileRootKeys::new(dir.path().join("root-keys"));
        let acme = Id::parse("acme").unwrap();
        let key = keys.create(&acme).unwrap();
        let other = keys.create(&Id::parse("acmeco").unwrap()).unwrap();

        let kept = keys.archive(&acme, &key, "20261212T120000Z-acme").unwrap();

        let expected = dir
            .path()
            .join("root-keys-archive/20261212T120000Z-acme")
            .join(format!("{}.key", key.fingerprint()));
        assert_eq!(kept, expected.display().to_string());
        assert!(expected.is_file(), "the file is in the archive");
        assert!(!keys.holds(&acme, &key), "the store no longer holds it");
        assert!(
            keys.sign(&acme, &key, b"x", "test").is_err(),
            "nothing signs from the archive"
        );
        assert!(
            !dir.path().join("root-keys/acme").exists(),
            "the org's empty folder went"
        );
        assert!(
            keys.holds(&Id::parse("acmeco").unwrap(), &other),
            "another org's key stays"
        );
        assert!(
            keys.archive(&acme, &key, "20261212T120000Z-acme").is_err(),
            "a key that is not there is not archived"
        );
    }

    #[test]
    fn signing_asks_for_the_passphrase_each_time_and_a_wrong_one_signs_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (keys, prompt, org, public) = sealed_keys(dir.path());
        prompt.typing(&[WORDS, WORDS]);
        let first = keys.sign(&org, &public, b"one", "x").unwrap();
        let second = keys.sign(&org, &public, b"two", "x").unwrap();
        assert!(public.verify(b"one", &first) && public.verify(b"two", &second));
        assert_eq!(prompt.asked(), (1, 2), "one question for each signing");

        prompt.typing(&["Tr0ub4dor", "Tr0ub4dor", "Tr0ub4dor"]);
        let refused = keys.sign(&org, &public, b"three", "x").unwrap_err();
        assert_eq!(refused, root_key_seal::WRONG_OR_DAMAGED);
        assert!(
            !refused.contains("Tr0ub4dor") && !refused.contains(WORDS),
            "{refused}"
        );
        assert_eq!(
            prompt.asked(),
            (1, 5),
            "asked again after each wrong one, three times in all"
        );

        prompt.typing(&["Tr0ub4dor", WORDS]);
        let after_a_slip = keys.sign(&org, &public, b"four", "x").unwrap();
        assert!(
            public.verify(b"four", &after_a_slip),
            "a wrong one is asked again"
        );
    }

    #[test]
    fn several_versions_in_a_run_ask_once() {
        let dir = tempfile::tempdir().unwrap();
        let (keys, prompt, org, public) = sealed_keys(dir.path());
        prompt.typing(&[WORDS]);
        let mut signatures = vec![];
        keys.with_signer(&org, &public, "Sign 3 changes", &mut |sign| {
            for message in [b"a".as_slice(), b"b", b"c"] {
                signatures.push((message.to_vec(), sign(message)?));
            }
            Ok(())
        })
        .unwrap();
        assert!(signatures
            .iter()
            .all(|(message, signature)| public.verify(message, signature)));
        assert_eq!(prompt.asked(), (1, 1), "one question for the run");
        prompt.typing(&["Tr0ub4dor", "Tr0ub4dor", "Tr0ub4dor"]);
        let mut ran = false;
        let refused = keys.with_signer(&org, &public, "x", &mut |_| {
            ran = true;
            Ok(())
        });
        assert!(
            refused.is_err() && !ran,
            "nothing runs when the passphrase is wrong"
        );
    }

    #[test]
    fn a_key_made_without_a_passphrase_asks_nothing_and_a_person_who_gives_up_leaves_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let prompt = Arc::new(Scripted::default());
        let keys = FileRootKeys::new(dir.path().join("root-keys")).asking(prompt.clone());
        let org = Id::parse("acme").unwrap();
        let public = keys.create(&org).unwrap();
        assert!(!keys.asks_for(&org, &public));
        let text = fs::read_to_string(keys.path(&org, &public).unwrap()).unwrap();
        assert!(!root_key_seal::is_sealed(&text), "a plain file, as before");
        assert!(public.verify(b"m", &keys.sign(&org, &public, b"m", "x").unwrap()));
        assert_eq!(
            prompt.asked(),
            (1, 0),
            "asked how to keep the new key, never to sign"
        );

        let other = tempfile::tempdir().unwrap();
        let giving_up = Scripted::keeping_new_keys_under(WORDS);
        *giving_up.gives_up.lock().unwrap() = true;
        let keys = FileRootKeys::new(other.path().join("root-keys")).asking(giving_up);
        assert!(keys.create(&org).is_err());
        assert!(
            !other.path().join("root-keys").exists(),
            "nothing was written"
        );
    }

    #[test]
    fn a_sealed_file_is_refused_where_nothing_can_ask_and_where_the_person_gives_up() {
        let dir = tempfile::tempdir().unwrap();
        let (keys, prompt, org, public) = sealed_keys(dir.path());
        let without = FileRootKeys::new(dir.path().join("root-keys"));
        let why = without.sign(&org, &public, b"m", "x").unwrap_err();
        assert!(
            why.contains("passphrase") && why.contains("nothing here can ask"),
            "{why}"
        );
        *prompt.gives_up.lock().unwrap() = true;
        assert_eq!(
            keys.sign(&org, &public, b"m", "x").unwrap_err(),
            "no terminal"
        );
    }

    #[test]
    fn a_sealed_file_moved_to_another_org_or_another_name_does_not_open() {
        let dir = tempfile::tempdir().unwrap();
        let (keys, prompt, org, public) = sealed_keys(dir.path());
        let path = keys.path(&org, &public).unwrap();
        let other = Id::parse("other").unwrap();
        let moved = keys.path(&other, &public).unwrap();
        fs::create_dir_all(moved.parent().unwrap()).unwrap();
        fs::copy(&path, &moved).unwrap();
        prompt.typing(&[WORDS, WORDS, WORDS]);
        assert_eq!(
            keys.sign(&other, &public, b"m", "x").unwrap_err(),
            root_key_seal::WRONG_OR_DAMAGED,
            "bound to the org it was made for"
        );
        let stranger = AccountKey::generate().public();
        let renamed = keys.path(&org, &stranger).unwrap();
        fs::copy(&path, &renamed).unwrap();
        prompt.typing(&[WORDS, WORDS, WORDS]);
        assert!(
            keys.sign(&org, &stranger, b"m", "x").is_err(),
            "bound to the key it was made for, and it does not hold the stranger's key"
        );
    }

    #[test]
    fn the_directory_comes_from_an_absolute_config_or_home_and_never_from_nothing() {
        let some = |text: &str| Some(std::ffi::OsString::from(text));
        assert_eq!(
            dir_from(some("/cfg"), some("/home/alice")).unwrap(),
            PathBuf::from("/cfg/agency/root-keys")
        );
        assert_eq!(
            dir_from(None, some("/home/alice")).unwrap(),
            PathBuf::from("/home/alice/.config/agency/root-keys")
        );
        assert_eq!(
            dir_from(some("relative"), some("/home/alice")).unwrap(),
            PathBuf::from("/home/alice/.config/agency/root-keys"),
            "a relative XDG_CONFIG_HOME is ignored"
        );
        assert!(dir_from(None, None).is_err());
        assert!(
            dir_from(some(""), some("")).is_err(),
            "empty is not a place"
        );
        assert!(
            dir_from(None, some("home")).is_err(),
            "nor is a relative home"
        );
    }

    #[test]
    fn without_a_directory_nothing_is_held_and_making_or_using_a_key_says_why() {
        let keys = FileRootKeys {
            dir: dir_from(None, None),
            passphrases: None,
        };
        let org = Id::parse("acme").unwrap();
        let key = AccountKey::generate().public();
        assert!(!keys.holds(&org, &key));
        let why = keys.create(&org).unwrap_err();
        assert!(why.contains("HOME"), "{why}");
        assert!(keys
            .sign(&org, &key, b"text", "x")
            .unwrap_err()
            .contains("HOME"));
    }

    #[test]
    fn a_key_is_kept_privately_read_only_to_sign_and_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        let keys = FileRootKeys::new(dir.path().join("root-keys"));
        let org = Id::parse("acme").unwrap();
        let public = keys.create(&org).unwrap();
        assert!(keys.holds(&org, &public));
        let path = keys.path(&org, &public).unwrap();
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(path.parent().unwrap()), 0o700);
        let signature = keys.sign(&org, &public, b"text", "test").unwrap();
        assert!(public.verify(b"text", &signature));
        let other = Id::parse("other").unwrap();
        assert!(!keys.holds(&other, &public), "kept per org");
        assert!(keys.sign(&other, &public, b"text", "test").is_err());
        keys.forget(&org, &public).unwrap();
        assert!(!keys.holds(&org, &public));
        assert!(keys.sign(&org, &public, b"text", "test").is_err());
    }
}
