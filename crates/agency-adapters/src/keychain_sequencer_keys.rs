//! Sequencer keys (agency#684) in the macOS login keychain, under a service of their own, so a sequencer key
//! item is never read as a root key item and the other way round. The mark path is their only reader, and signs
//! with them without asking anyone: this store has no presence prompt, and reads a seed only to sign. The
//! keychain lets only the binary that made an item read it without its own prompt, so another program of the same
//! OS user (a script, `security`) gets that prompt, which a file's mode cannot give.
use crate::keychain_root_keys::{name, SecretStore, WOULD_ASK};
use crate::sequencer_keys::IN_FILES_SETTING;
use agency_core::ports::SequencerKeys;
use agency_proto::{AccountKey, Id, PublicKey};

/// The keychain service the items are kept under; each item's account is `<org>/<fingerprint>`.
pub const SERVICE: &str = "agency sequencer key";

pub struct KeychainSequencerKeys {
    store: Box<dyn SecretStore>,
}

impl KeychainSequencerKeys {
    pub fn new(store: Box<dyn SecretStore>) -> Self {
        Self { store }
    }

    /// The login keychain, read without ever asking: the node reads the key on its own, from a handler that holds an
    /// org's versions, and a question on the owner's screen would keep them held until somebody answered it.
    #[cfg(target_os = "macos")]
    pub fn login() -> Self {
        Self::new(Box::new(
            crate::keychain_root_keys::macos::LoginKeychain::unattended_under(SERVICE),
        ))
    }

    /// The key's seed, read only if the keychain gives it without asking, and only if it is the key asked for.
    fn read(&self, org: &Id, key: &PublicKey) -> Result<AccountKey, String> {
        if !self.store.has(&name(org, key))? {
            return Err(format!(
                "no sequencer key of {org} with fingerprint {}",
                key.fingerprint()
            ));
        }
        let raw = self.store.get(&name(org, key)).map_err(|why| {
            if why.starts_with(WOULD_ASK) {
                format!(
                    "{why}; it asks again whenever the program was rebuilt or updated since it made the key: \
                     run `agency sequencer-key-set --org {org}` again, which makes a key this program made itself"
                )
            } else {
                why
            }
        })?;
        let text = String::from_utf8(raw)
            .map_err(|_| "the keychain item is not a sequencer key".to_owned())?;
        let secret = AccountKey::from_encoded(text.trim())
            .ok_or("the keychain item is not a sequencer key")?;
        if &secret.public() != key {
            return Err("the keychain item holds another key".into());
        }
        Ok(secret)
    }
}

impl SequencerKeys for KeychainSequencerKeys {
    fn create(&self, org: &Id) -> Result<PublicKey, String> {
        let secret = AccountKey::generate();
        let public = secret.public();
        self.store
            .put(&name(org, &public), secret.encoded().as_bytes())?;
        Ok(public)
    }

    /// Only a key the keychain says it holds; a keychain that cannot answer (locked) holds nothing here, and the
    /// versions wait to be marked.
    fn holds(&self, org: &Id, key: &PublicKey) -> bool {
        self.store.has(&name(org, key)).unwrap_or(false)
    }

    fn sign(&self, org: &Id, key: &PublicKey, message: &[u8]) -> Result<String, String> {
        Ok(self.read(org, key)?.sign(message))
    }

    fn remove(&self, org: &Id, key: &PublicKey) -> Result<(), String> {
        self.store.delete(&name(org, key))
    }

    fn archive(&self, org: &Id, key: &PublicKey, name: &str) -> Result<String, String> {
        crate::keychain_root_keys::archive_item(self.store.as_ref(), org, key, name)
    }

    fn check_readable(&self, org: &Id, key: &PublicKey) -> Result<(), String> {
        self.read(org, key).map(|_| ())
    }

    fn absence_hint(&self) -> String {
        format!(
            "; a key made with {IN_FILES_SETTING}=1 is kept in a file, which this node reads only when it runs with {IN_FILES_SETTING}=1 again"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keychain_root_keys::{self, KeychainRootKeys, Presence};
    use agency_core::ports::RootKeys;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    /// What a keychain keeps: a secret for each service and item name.
    type Items = HashMap<(String, String), Vec<u8>>;

    /// A keychain of every service, as a shared map; a store sees only the items of its own service.
    #[derive(Clone, Default)]
    struct Keychain(Arc<Mutex<Items>>);

    struct Service {
        keychain: Keychain,
        name: &'static str,
        reads: Arc<Mutex<usize>>,
    }

    impl Keychain {
        fn under(&self, name: &'static str) -> Service {
            Service {
                keychain: self.clone(),
                name,
                reads: Arc::default(),
            }
        }
    }

    impl Service {
        fn key(&self, item: &str) -> (String, String) {
            (self.name.to_owned(), item.to_owned())
        }
    }

    impl SecretStore for Service {
        fn put(&self, item: &str, secret: &[u8]) -> Result<(), String> {
            self.keychain
                .0
                .lock()
                .unwrap()
                .insert(self.key(item), secret.to_vec());
            Ok(())
        }
        fn has(&self, item: &str) -> Result<bool, String> {
            Ok(self
                .keychain
                .0
                .lock()
                .unwrap()
                .contains_key(&self.key(item)))
        }
        fn get(&self, item: &str) -> Result<Vec<u8>, String> {
            *self.reads.lock().unwrap() += 1;
            self.keychain
                .0
                .lock()
                .unwrap()
                .get(&self.key(item))
                .cloned()
                .ok_or_else(|| "none".into())
        }
        fn delete(&self, item: &str) -> Result<(), String> {
            self.keychain.0.lock().unwrap().remove(&self.key(item));
            Ok(())
        }
    }

    /// A keychain that does not answer: it is locked.
    struct Locked;

    impl SecretStore for Locked {
        fn put(&self, _: &str, _: &[u8]) -> Result<(), String> {
            Err("the keychain is locked".into())
        }
        fn has(&self, _: &str) -> Result<bool, String> {
            Err("the keychain is locked".into())
        }
        fn get(&self, _: &str) -> Result<Vec<u8>, String> {
            Err("the keychain is locked".into())
        }
        fn delete(&self, _: &str) -> Result<(), String> {
            Err("the keychain is locked".into())
        }
    }

    /// A keychain that would ask the owner before it gives the item, and was told not to: `has` answers, `get` says why not.
    struct WouldAsk(Service);

    impl SecretStore for WouldAsk {
        fn put(&self, item: &str, secret: &[u8]) -> Result<(), String> {
            self.0.put(item, secret)
        }
        fn has(&self, item: &str) -> Result<bool, String> {
            self.0.has(item)
        }
        fn get(&self, _: &str) -> Result<Vec<u8>, String> {
            Err(format!(
                "{WOULD_ASK} before giving this program the key (User interaction is not allowed.)"
            ))
        }
        fn delete(&self, item: &str) -> Result<(), String> {
            self.0.delete(item)
        }
    }

    struct Yes;
    impl Presence for Yes {
        fn confirm(&self, _: &str) -> Result<(), String> {
            Ok(())
        }
    }

    fn acme() -> Id {
        Id::parse("acme").unwrap()
    }

    #[test]
    fn a_key_is_made_found_and_signs_with_nobody_asked() {
        let keychain = Keychain::default();
        let service = keychain.under(SERVICE);
        let reads = service.reads.clone();
        let keys = KeychainSequencerKeys::new(Box::new(service));
        let key = keys.create(&acme()).unwrap();
        assert!(keys.holds(&acme(), &key));
        assert_eq!(*reads.lock().unwrap(), 0, "making and finding read no seed");
        let signature = keys.sign(&acme(), &key, b"mark").unwrap();
        assert!(key.verify(b"mark", &signature));
        assert_eq!(*reads.lock().unwrap(), 1, "a seed is read only to sign");
    }

    #[test]
    fn a_key_of_another_org_or_that_is_not_here_signs_nothing() {
        let keychain = Keychain::default();
        let keys = KeychainSequencerKeys::new(Box::new(keychain.under(SERVICE)));
        let key = keys.create(&acme()).unwrap();
        let other = Id::parse("other").unwrap();
        assert!(!keys.holds(&other, &key));
        let why = keys.sign(&other, &key, b"mark").unwrap_err();
        assert!(why.contains("no sequencer key of other"), "{why}");
        let stranger = AccountKey::generate().public();
        assert!(!keys.holds(&acme(), &stranger));
        assert!(keys.sign(&acme(), &stranger, b"mark").is_err());
    }

    #[test]
    fn an_item_that_is_not_a_seed_or_holds_another_key_signs_nothing() {
        let keychain = Keychain::default();
        let service = keychain.under(SERVICE);
        let key = AccountKey::generate().public();
        let keys = KeychainSequencerKeys::new(Box::new(keychain.under(SERVICE)));
        service.put(&name(&acme(), &key), b"not a key").unwrap();
        let why = keys.sign(&acme(), &key, b"mark").unwrap_err();
        assert!(why.contains("not a sequencer key"), "{why}");
        let another = AccountKey::generate();
        service
            .put(&name(&acme(), &key), another.encoded().as_bytes())
            .unwrap();
        let why = keys.sign(&acme(), &key, b"mark").unwrap_err();
        assert!(why.contains("another key"), "{why}");
    }

    #[test]
    fn a_root_key_item_and_a_sequencer_key_item_are_never_read_as_each_other() {
        let keychain = Keychain::default();
        let root = KeychainRootKeys::new(
            Box::new(keychain.under(keychain_root_keys::SERVICE)),
            Box::new(Yes),
        );
        let sequencer = KeychainSequencerKeys::new(Box::new(keychain.under(SERVICE)));
        let root_key = root.create(&acme()).unwrap();
        let sequencer_key = sequencer.create(&acme()).unwrap();
        assert!(root.holds(&acme(), &root_key) && sequencer.holds(&acme(), &sequencer_key));
        assert!(!sequencer.holds(&acme(), &root_key));
        assert!(sequencer.sign(&acme(), &root_key, b"mark").is_err());
        assert!(!root.holds(&acme(), &sequencer_key));
        assert!(root.sign(&acme(), &sequencer_key, b"text", "Sign").is_err());
    }

    #[test]
    fn a_locked_keychain_holds_nothing_here_and_signing_says_it_is_locked() {
        let keys = KeychainSequencerKeys::new(Box::new(Locked));
        let key = AccountKey::generate().public();
        assert!(!keys.holds(&acme(), &key));
        let why = keys.sign(&acme(), &key, b"mark").unwrap_err();
        assert!(why.contains("locked"), "{why}");
        assert!(keys.create(&acme()).unwrap_err().contains("locked"));
    }

    #[test]
    fn a_key_the_keychain_would_ask_for_fails_at_once_and_says_what_mends_it() {
        let keychain = Keychain::default();
        let keys = KeychainSequencerKeys::new(Box::new(WouldAsk(keychain.under(SERVICE))));
        let key = keys.create(&acme()).unwrap();
        assert!(keys.holds(&acme(), &key), "finding the key asks nothing");
        for why in [
            keys.check_readable(&acme(), &key).unwrap_err(),
            keys.sign(&acme(), &key, b"mark").unwrap_err(),
        ] {
            assert!(why.contains("interaction is not allowed"), "{why}");
            assert!(
                why.contains("agency sequencer-key-set --org acme"),
                "it says what to do: {why}"
            );
        }
    }

    #[test]
    fn a_key_is_readable_when_the_keychain_gives_it_without_asking() {
        let keychain = Keychain::default();
        let keys = KeychainSequencerKeys::new(Box::new(keychain.under(SERVICE)));
        let key = keys.create(&acme()).unwrap();
        assert_eq!(keys.check_readable(&acme(), &key), Ok(()));
        assert!(keys
            .check_readable(&acme(), &AccountKey::generate().public())
            .is_err());
    }

    #[test]
    fn a_removed_key_is_gone_and_another_is_not_touched() {
        let keychain = Keychain::default();
        let keys = KeychainSequencerKeys::new(Box::new(keychain.under(SERVICE)));
        let (old, new) = (keys.create(&acme()).unwrap(), keys.create(&acme()).unwrap());
        keys.remove(&acme(), &old).unwrap();
        assert!(!keys.holds(&acme(), &old) && keys.holds(&acme(), &new));
        assert_eq!(
            keys.remove(&acme(), &old),
            Ok(()),
            "nothing to remove is no error"
        );
    }

    #[test]
    fn a_missing_key_says_where_a_key_made_in_a_file_is_found() {
        let keys = KeychainSequencerKeys::new(Box::new(Keychain::default().under(SERVICE)));
        assert!(keys.absence_hint().contains(IN_FILES_SETTING));
    }

    #[test]
    fn the_services_are_two_names() {
        assert_ne!(SERVICE, keychain_root_keys::SERVICE);
        assert_eq!(SERVICE, "agency sequencer key");
    }

    /// By hand, on a Mac, with two builds of this test program: what the keychain does for a key another build made
    /// (as after an update). Set `AGENCY_KEYCHAIN_PROBE` to `make` (makes a key and writes its name to the file
    /// `AGENCY_KEYCHAIN_PROBE_FILE`), `probe` (says what finding the key and reading it do, and how long they take;
    /// give it a time limit, in case the keychain does ask) or `clean` (removes the key), each run by the build the
    /// phase names.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn the_login_keychain_for_a_key_another_build_made() {
        let (Ok(phase), Ok(file)) = (
            std::env::var("AGENCY_KEYCHAIN_PROBE"),
            std::env::var("AGENCY_KEYCHAIN_PROBE_FILE"),
        ) else {
            return;
        };
        let keys = KeychainSequencerKeys::login();
        let read_key = || {
            PublicKey::try_from(std::fs::read_to_string(&file).unwrap().trim().to_owned()).unwrap()
        };
        match phase.as_str() {
            "make" => std::fs::write(&file, keys.create(&acme()).unwrap().encoded()).unwrap(),
            "probe" => {
                let key = read_key();
                let started = std::time::Instant::now();
                println!("holds: {}", keys.holds(&acme(), &key));
                println!("after holds: {:?}", started.elapsed());
                println!("check_readable: {:?}", keys.check_readable(&acme(), &key));
                println!("after check_readable: {:?}", started.elapsed());
            }
            "clean" => keys.remove(&acme(), &read_key()).unwrap(),
            other => panic!("AGENCY_KEYCHAIN_PROBE is make, probe or clean, not {other}"),
        }
    }

    /// Against the real login keychain, by hand, on a Mac: `cargo test -p agency-adapters --
    /// --ignored the_login_keychain_keeps_sequencer_keys`. Makes a key, finds it, signs with it (the keychain
    /// asks for nothing: the test binary made the item), and removes it; the same name under the root keys'
    /// service is another item.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn the_login_keychain_keeps_sequencer_keys_apart_from_root_keys() {
        use crate::keychain_root_keys::macos::LoginKeychain;
        let org = acme();
        let keys = KeychainSequencerKeys::login();
        let key = keys.create(&org).unwrap();
        let root_service = LoginKeychain::under(keychain_root_keys::SERVICE);
        assert_eq!(root_service.has(&name(&org, &key)), Ok(false));
        assert!(keys.holds(&org, &key));
        let signature = keys.sign(&org, &key, b"mark").unwrap();
        assert!(key.verify(b"mark", &signature));
        assert!(
            security_framework::os::macos::keychain::SecKeychain::user_interaction_allowed()
                .unwrap(),
            "the read that must not ask puts the keychain's questions back when it ends"
        );
        LoginKeychain::under(SERVICE)
            .delete(&name(&org, &key))
            .unwrap();
        assert!(!keys.holds(&org, &key));
    }
}
