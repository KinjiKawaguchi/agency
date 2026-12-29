//! Root keys in the macOS login keychain, signed with only after the owner's presence (Touch ID or the
//! login password). The seed is a generic password item made by the agency binary, so the keychain lets
//! only that binary read it without the keychain's own prompt; any other program (a script, `security`)
//! gets that prompt. The binary asks for presence before it reads the seed, and reads it only to sign,
//! never at start, so a process of the owner's OS user can neither read the key silently nor sign with
//! it unseen. The Secure Enclave cannot hold it: it holds P-256 keys only, and root keys are Ed25519.
use agency_core::ports::{AllowedSigner, RootKeys, RootSigner};
use agency_proto::{AccountKey, Id, PublicKey};

/// The keychain service the items are kept under; each item's account is `<org>/<fingerprint>`.
pub const SERVICE: &str = "agency root key";

/// How an error of an unattended read begins when the keychain would have asked the owner before giving the item.
pub const WOULD_ASK: &str = "the keychain would ask";

/// Counts the sections of a process that switch one thing off, which stays off until the last of them ends: the
/// keychain's questions are one setting of the whole process, and a section that ended while another still ran would
/// put them back on under it.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) struct Nesting {
    depth: std::sync::Mutex<usize>,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
impl Nesting {
    pub(crate) const fn new() -> Self {
        Self {
            depth: std::sync::Mutex::new(0),
        }
    }

    /// Enters a section: `off` runs when it is the first, and a section whose `off` failed is not entered.
    pub(crate) fn enter(&self, off: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
        let mut depth = self.depth.lock().unwrap();
        if *depth == 0 {
            off()?;
        }
        *depth += 1;
        Ok(())
    }

    /// Ends a section: `on` runs when it was the last.
    pub(crate) fn leave(&self, on: impl FnOnce()) {
        let mut depth = self.depth.lock().unwrap();
        *depth = depth.saturating_sub(1);
        if *depth == 0 {
            on();
        }
    }
}

/// Where the seeds are kept: the login keychain, or a stand-in in tests.
pub trait SecretStore: Send + Sync {
    fn put(&self, name: &str, secret: &[u8]) -> Result<(), String>;
    /// Whether an item exists, without reading its secret; an error when the keychain cannot say (it is
    /// locked, or would not answer), which is not the same as not holding the key.
    fn has(&self, name: &str) -> Result<bool, String>;
    fn get(&self, name: &str) -> Result<Vec<u8>, String>;
    fn delete(&self, name: &str) -> Result<(), String>;
}

/// The owner's confirmation before a root signature, with what is to be signed.
pub trait Presence: Send + Sync {
    fn confirm(&self, reason: &str) -> Result<(), String>;
}

pub struct KeychainRootKeys {
    store: Box<dyn SecretStore>,
    presence: Box<dyn Presence>,
}

/// The name of a key's item in the keychain; the sequencer keys' items are named the same, under a service of their own.
pub(crate) fn name(org: &Id, key: &PublicKey) -> String {
    format!("{org}/{}", key.fingerprint())
}

/// Moves the item of `key` to `archive/<archive>/<fingerprint>` under the same service, which no read of a key of an org
/// names (theirs have one slash, an archived one two), and answers that name. The secret is written there before the
/// item is deleted, so a failure keeps it in one of the two.
pub(crate) fn archive_item(
    store: &dyn SecretStore,
    org: &Id,
    key: &PublicKey,
    archive: &str,
) -> Result<String, String> {
    let from = name(org, key);
    let to = format!("archive/{archive}/{}", key.fingerprint());
    if !store.has(&from)? {
        return Err(format!("the keychain holds no item {from}"));
    }
    if store.has(&to)? {
        return Err(format!("the keychain holds an item {to} already"));
    }
    let secret = zeroize::Zeroizing::new(store.get(&from)?);
    store.put(&to, &secret)?;
    store.delete(&from)?;
    Ok(format!("the login keychain, item {to}"))
}

impl KeychainRootKeys {
    pub fn new(store: Box<dyn SecretStore>, presence: Box<dyn Presence>) -> Self {
        Self { store, presence }
    }

    /// The login keychain, with Touch ID or the login password before each signature.
    #[cfg(target_os = "macos")]
    pub fn login() -> Self {
        Self::new(
            Box::new(macos::LoginKeychain::under(SERVICE)),
            Box::new(macos::DeviceOwner),
        )
    }
}

impl KeychainRootKeys {
    /// Asks for presence once, saying `purpose`, then reads the seed: only for a key that is here, and only
    /// after the owner confirmed.
    fn unlock(&self, org: &Id, key: &PublicKey, purpose: &str) -> Result<AccountKey, String> {
        if !self.store.has(&name(org, key))? {
            return Err(format!(
                "no root key of {org} with fingerprint {}",
                key.fingerprint()
            ));
        }
        self.presence.confirm(purpose)?;
        let raw = self.store.get(&name(org, key))?;
        let text =
            String::from_utf8(raw).map_err(|_| "the keychain item is not a root key".to_owned())?;
        let secret =
            AccountKey::from_encoded(text.trim()).ok_or("the keychain item is not a root key")?;
        if &secret.public() != key {
            return Err("the keychain item holds another key".into());
        }
        Ok(secret)
    }
}

impl RootKeys for KeychainRootKeys {
    fn needs_recovery(&self) -> bool {
        true
    }

    fn create(&self, org: &Id) -> Result<PublicKey, String> {
        let secret = AccountKey::generate();
        let public = secret.public();
        self.store
            .put(&name(org, &public), secret.encoded().as_bytes())?;
        Ok(public)
    }

    /// Only a key the keychain says it holds: a recovery finishes only where its new root key really is.
    fn holds(&self, org: &Id, key: &PublicKey) -> bool {
        self.store.has(&name(org, key)).unwrap_or(false)
    }

    /// A keychain that cannot answer (locked) may hold the key: the node then still knows it is the root,
    /// and the signature itself says the keychain is locked, instead of every root command saying this node
    /// does not hold the root key.
    fn may_hold(&self, org: &Id, key: &PublicKey) -> bool {
        self.store.has(&name(org, key)).unwrap_or(true)
    }

    fn needs_presence(&self) -> bool {
        true
    }

    fn prompts_on_screen(&self) -> bool {
        true
    }

    fn ask(&self, org: &Id, key: &PublicKey, purpose: &str) -> Result<AllowedSigner, String> {
        let secret = self.unlock(org, key, purpose)?;
        Ok(Box::new(move |message: &[u8]| Ok(secret.sign(message))))
    }

    fn sign(
        &self,
        org: &Id,
        key: &PublicKey,
        message: &[u8],
        purpose: &str,
    ) -> Result<String, String> {
        let secret = self.unlock(org, key, purpose)?;
        Ok(secret.sign(message))
    }

    fn with_signer(
        &self,
        org: &Id,
        key: &PublicKey,
        purpose: &str,
        work: &mut dyn FnMut(&RootSigner) -> Result<(), String>,
    ) -> Result<(), String> {
        let secret = self.unlock(org, key, purpose)?;
        let signer = |message: &[u8]| Ok(secret.sign(message));
        work(&signer)
    }

    fn forget(&self, org: &Id, key: &PublicKey) -> Result<(), String> {
        self.store.delete(&name(org, key))
    }

    /// Asks nothing: the caller asked for presence before it archives.
    fn archive(&self, org: &Id, key: &PublicKey, name: &str) -> Result<String, String> {
        archive_item(self.store.as_ref(), org, key, name)
    }
}

#[cfg(target_os = "macos")]
pub(crate) mod macos {
    use super::{Nesting, Presence, SecretStore, WOULD_ASK};
    use block2::RcBlock;
    use objc2::runtime::Bool;
    use objc2_foundation::{NSError, NSString};
    use objc2_local_authentication::{LAContext, LAPolicy};
    use security_framework::item::{ItemClass, ItemSearchOptions};
    use security_framework::os::macos::keychain::{KeychainUserInteractionLock, SecKeychain};
    use security_framework::passwords::{
        delete_generic_password, get_generic_password, set_generic_password,
    };
    use std::sync::mpsc;
    use std::sync::Mutex;
    use std::time::Duration;

    /// `errSecItemNotFound`: the keychain answered, and holds no such item.
    const ITEM_NOT_FOUND: i32 = -25300;
    /// `errSecInteractionNotAllowed`: the keychain would have asked the owner, and was told not to.
    const INTERACTION_NOT_ALLOWED: i32 = -25308;
    /// `errSecAuthFailed`: what a read that would have asked answers, when the question is switched off, for an item
    /// another build of the program made (measured on a Mac, with two builds).
    const AUTH_FAILED: i32 = -25293;

    /// The login keychain's generic passwords of one service: a store of root keys and a store of sequencer keys
    /// are told apart by it, so an item of one is never found as an item of the other.
    pub struct LoginKeychain {
        service: &'static str,
        is_asking_allowed: bool,
    }

    impl LoginKeychain {
        /// A keychain that may ask the owner before it gives an item (as it does the first time a rebuilt or updated
        /// program reads an item an older one made): for what a person is at the machine for.
        pub const fn under(service: &'static str) -> Self {
            Self {
                service,
                is_asking_allowed: true,
            }
        }

        /// A keychain that never puts its question on the owner's screen or waits for an answer: a read that would
        /// ask fails at once with an error that begins `WOULD_ASK`. For what the node reads on its own.
        pub const fn unattended_under(service: &'static str) -> Self {
            Self {
                service,
                is_asking_allowed: false,
            }
        }
    }

    /// The keychain's questions are off in this process while any `Quiet` lives, and on again when the last one ends.
    static NO_QUESTIONS: Nesting = Nesting::new();
    static HELD: Mutex<Option<KeychainUserInteractionLock>> = Mutex::new(None);

    /// A section in which the keychain asks nobody anything.
    pub(super) struct Quiet;

    impl Quiet {
        pub(super) fn begin() -> Result<Self, String> {
            NO_QUESTIONS.enter(|| {
                let lock = SecKeychain::disable_user_interaction().map_err(|error| {
                    format!("the keychain's question could not be turned off: {error}")
                })?;
                *HELD.lock().unwrap() = Some(lock);
                Ok(())
            })?;
            Ok(Self)
        }
    }

    impl Drop for Quiet {
        fn drop(&mut self) {
            // Dropping the lock puts the questions back.
            NO_QUESTIONS.leave(|| drop(HELD.lock().unwrap().take()));
        }
    }

    impl LoginKeychain {
        /// For the length of a read or a removal when this keychain never asks. It is a setting of this process, so what
        /// another store that may ask does in the same moment would fail instead of asking.
        fn quiet(&self) -> Result<Option<Quiet>, String> {
            if self.is_asking_allowed {
                return Ok(None);
            }
            Quiet::begin().map(Some)
        }
    }

    impl SecretStore for LoginKeychain {
        fn put(&self, name: &str, secret: &[u8]) -> Result<(), String> {
            set_generic_password(self.service, name, secret)
                .map_err(|error| format!("the keychain did not keep the key: {error}"))
        }

        fn has(&self, name: &str) -> Result<bool, String> {
            let mut search = ItemSearchOptions::new();
            search
                .class(ItemClass::generic_password())
                .service(self.service)
                .account(name)
                .load_attributes(true)
                .skip_authenticated_items(true)
                .limit(1);
            // No dialog from a search: the node's server asks whether it holds a key, and must never put the
            // keychain's unlock question on the owner's screen.
            match search.search() {
                Ok(found) => Ok(!found.is_empty()),
                Err(error) if error.code() == ITEM_NOT_FOUND => Ok(false),
                Err(error) => Err(format!(
                    "the keychain did not answer (it may be locked): {error}"
                )),
            }
        }

        fn get(&self, name: &str) -> Result<Vec<u8>, String> {
            let _quiet = self.quiet()?;
            get_generic_password(self.service, name).map_err(|error| {
                let would_ask = error.code() == INTERACTION_NOT_ALLOWED
                    || (!self.is_asking_allowed && error.code() == AUTH_FAILED);
                if would_ask {
                    format!(
                        "{WOULD_ASK} before giving this program the key, and this read waits for nobody ({error})"
                    )
                } else {
                    format!("the keychain did not give the key (was its question refused?): {error}")
                }
            })
        }

        fn delete(&self, name: &str) -> Result<(), String> {
            let _quiet = self.quiet()?;
            match delete_generic_password(self.service, name) {
                Ok(()) => Ok(()),
                Err(error) if error.code() == ITEM_NOT_FOUND => Ok(()),
                Err(error) => Err(format!("the keychain did not remove the key: {error}")),
            }
        }
    }

    /// Touch ID, or the login password where there is no Touch ID, through LocalAuthentication.
    pub struct DeviceOwner;

    /// How long the owner has to answer the prompt.
    const ANSWER_WITHIN: Duration = Duration::from_secs(120);

    impl Presence for DeviceOwner {
        fn confirm(&self, reason: &str) -> Result<(), String> {
            let (sender, answer) = mpsc::channel::<Result<(), String>>();
            let reply = RcBlock::new(move |success: Bool, error: *mut NSError| {
                // LocalAuthentication's own words: a cancelled prompt, no password set, Touch ID locked out.
                // SAFETY: on failure the error is a valid NSError for the duration of the call.
                let why = if error.is_null() {
                    "the owner did not confirm".to_owned()
                } else {
                    unsafe { (*error).localizedDescription() }.to_string()
                };
                let _ = sender.send(if success.as_bool() { Ok(()) } else { Err(why) });
            });
            // SAFETY: the context lives until the answer arrives or the wait ends, and the reply block
            // owns only a channel sender.
            let context = unsafe { LAContext::new() };
            unsafe {
                context.evaluatePolicy_localizedReason_reply(
                    LAPolicy::DeviceOwnerAuthentication,
                    &NSString::from_str(reason),
                    &reply,
                );
            }
            match answer.recv_timeout(ANSWER_WITHIN) {
                Ok(answer) => answer,
                Err(_) => {
                    // The prompt does not stay up unanswered after the node gave up on it.
                    unsafe { context.invalidate() };
                    Err("nobody answered the prompt in time".into())
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Recorded {
        items: HashMap<String, Vec<u8>>,
        reads: usize,
        prompts: Vec<String>,
        is_refusing: bool,
        is_locked: bool,
    }

    #[derive(Clone, Default)]
    struct Fake(Arc<Mutex<Recorded>>);

    impl SecretStore for Fake {
        fn put(&self, name: &str, secret: &[u8]) -> Result<(), String> {
            self.0
                .lock()
                .unwrap()
                .items
                .insert(name.into(), secret.to_vec());
            Ok(())
        }
        fn has(&self, name: &str) -> Result<bool, String> {
            let recorded = self.0.lock().unwrap();
            if recorded.is_locked {
                return Err("the keychain is locked".into());
            }
            Ok(recorded.items.contains_key(name))
        }
        fn get(&self, name: &str) -> Result<Vec<u8>, String> {
            let mut recorded = self.0.lock().unwrap();
            recorded.reads += 1;
            recorded
                .items
                .get(name)
                .cloned()
                .ok_or_else(|| "none".into())
        }
        fn delete(&self, name: &str) -> Result<(), String> {
            self.0.lock().unwrap().items.remove(name);
            Ok(())
        }
    }

    impl Presence for Fake {
        fn confirm(&self, reason: &str) -> Result<(), String> {
            let mut recorded = self.0.lock().unwrap();
            recorded.prompts.push(reason.into());
            if recorded.is_refusing {
                Err("the owner did not confirm".into())
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn the_secret_is_read_only_after_the_owner_confirms_and_only_to_sign() {
        let fake = Fake::default();
        let keys = KeychainRootKeys::new(Box::new(fake.clone()), Box::new(fake.clone()));
        let org = Id::parse("acme").unwrap();
        let key = keys.create(&org).unwrap();
        assert!(keys.holds(&org, &key));
        assert_eq!(
            fake.0.lock().unwrap().reads,
            0,
            "making and finding a key reads no secret"
        );

        fake.0.lock().unwrap().is_refusing = true;
        assert!(keys
            .sign(&org, &key, b"text", "Sign version 2 of Acme")
            .is_err());
        assert_eq!(
            fake.0.lock().unwrap().reads,
            0,
            "a refused prompt reads no secret"
        );

        fake.0.lock().unwrap().is_refusing = false;
        let signature = keys
            .sign(&org, &key, b"text", "Sign version 2 of Acme")
            .unwrap();
        assert!(key.verify(b"text", &signature));
        let recorded = fake.0.lock().unwrap();
        assert_eq!(recorded.reads, 1);
        assert_eq!(
            recorded.prompts, ["Sign version 2 of Acme"; 2],
            "the prompt says what it signs"
        );
    }

    #[test]
    fn a_key_of_another_org_or_a_forgotten_one_signs_nothing_and_asks_nothing() {
        let fake = Fake::default();
        let keys = KeychainRootKeys::new(Box::new(fake.clone()), Box::new(fake.clone()));
        let (acme, other) = (Id::parse("acme").unwrap(), Id::parse("other").unwrap());
        let key = keys.create(&acme).unwrap();
        assert!(keys.sign(&other, &key, b"text", "x").is_err());
        keys.forget(&acme, &key).unwrap();
        assert!(!keys.holds(&acme, &key));
        assert!(keys.sign(&acme, &key, b"text", "x").is_err());
        assert!(
            fake.0.lock().unwrap().prompts.is_empty(),
            "no prompt for a key that is not here"
        );
    }

    #[test]
    fn an_archived_item_keeps_the_secret_under_its_archive_name_and_signs_nothing() {
        let fake = Fake::default();
        let keys = KeychainRootKeys::new(Box::new(fake.clone()), Box::new(fake.clone()));
        let acme = Id::parse("acme").unwrap();
        let key = keys.create(&acme).unwrap();
        let secret = fake.0.lock().unwrap().items[&name(&acme, &key)].clone();

        let kept = keys.archive(&acme, &key, "20261212T120000Z-acme").unwrap();

        let archived = format!("archive/20261212T120000Z-acme/{}", key.fingerprint());
        assert!(kept.ends_with(&archived), "{kept}");
        assert_eq!(fake.0.lock().unwrap().items.get(&archived), Some(&secret));
        assert!(!keys.holds(&acme, &key));
        assert!(keys.sign(&acme, &key, b"x", "x").is_err());
        assert!(
            fake.0.lock().unwrap().prompts.is_empty(),
            "archiving asks nothing"
        );
        assert!(keys.archive(&acme, &key, "20261212T120000Z-acme").is_err());
    }

    #[test]
    fn a_run_of_signatures_asks_once_and_reads_the_secret_once() {
        let fake = Fake::default();
        let keys = KeychainRootKeys::new(Box::new(fake.clone()), Box::new(fake.clone()));
        let org = Id::parse("acme").unwrap();
        let key = keys.create(&org).unwrap();
        assert!(keys.needs_presence());
        let mut signatures = vec![];
        keys.with_signer(&org, &key, "Sign 2 changes for acme", &mut |sign| {
            signatures.push(sign(b"one")?);
            signatures.push(sign(b"two")?);
            Ok(())
        })
        .unwrap();
        assert!(key.verify(b"one", &signatures[0]) && key.verify(b"two", &signatures[1]));
        let recorded = fake.0.lock().unwrap();
        assert_eq!((recorded.prompts.len(), recorded.reads), (1, 1));
    }

    #[test]
    fn a_locked_keychain_still_holds_the_key_and_signing_says_it_is_locked() {
        let fake = Fake::default();
        let keys = KeychainRootKeys::new(Box::new(fake.clone()), Box::new(fake.clone()));
        let org = Id::parse("acme").unwrap();
        let key = keys.create(&org).unwrap();
        fake.0.lock().unwrap().is_locked = true;
        assert!(keys.may_hold(&org, &key), "the node is still the root");
        assert!(
            !keys.holds(&org, &key),
            "but nothing acts as if the key were surely here"
        );
        let why = keys.sign(&org, &key, b"text", "x").unwrap_err();
        assert!(why.contains("locked"), "{why}");
    }

    #[test]
    fn a_locked_keychain_is_said_so_and_is_not_a_missing_key() {
        let fake = Fake::default();
        let keys = KeychainRootKeys::new(Box::new(fake.clone()), Box::new(fake.clone()));
        let org = Id::parse("acme").unwrap();
        let key = keys.create(&org).unwrap();
        fake.0.lock().unwrap().is_locked = true;
        let why = keys.sign(&org, &key, b"text", "x").unwrap_err();
        assert!(why.contains("locked"), "{why}");
        assert!(
            fake.0.lock().unwrap().prompts.is_empty(),
            "no prompt before the keychain answers"
        );
    }

    #[test]
    fn a_setting_stays_off_until_the_last_section_ends() {
        use std::cell::Cell;
        let nesting = Nesting::new();
        let (offs, ons) = (Cell::new(0), Cell::new(0));
        let off = || {
            offs.set(offs.get() + 1);
            Ok(())
        };
        nesting.enter(off).unwrap();
        nesting.enter(off).unwrap();
        assert_eq!(offs.get(), 1, "it is switched off once, by the first");
        nesting.leave(|| ons.set(ons.get() + 1));
        assert_eq!(ons.get(), 0, "one section is still in it");
        nesting.leave(|| ons.set(ons.get() + 1));
        assert_eq!(ons.get(), 1, "the last puts it back");
        nesting.enter(off).unwrap();
        assert_eq!(offs.get(), 2, "and the next section switches it off again");
    }

    #[test]
    fn a_section_that_could_not_switch_it_off_is_not_entered() {
        let nesting = Nesting::new();
        assert!(nesting.enter(|| Err("no".into())).is_err());
        let ons = std::cell::Cell::new(0);
        nesting.enter(|| Ok(())).unwrap();
        nesting.leave(|| ons.set(ons.get() + 1));
        assert_eq!(ons.get(), 1, "the failed one left nothing to end");
    }

    /// Questions of the keychain are a setting of this process: overlapping quiet reads keep them off until the last one ends.
    #[cfg(target_os = "macos")]
    #[test]
    fn overlapping_quiet_reads_keep_the_keychains_questions_off_until_the_last_ends() {
        use security_framework::os::macos::keychain::SecKeychain;
        let allowed = || SecKeychain::user_interaction_allowed().unwrap();
        assert!(allowed());
        let first = macos::Quiet::begin().unwrap();
        let second = macos::Quiet::begin().unwrap();
        assert!(!allowed());
        drop(first);
        assert!(!allowed(), "the second is still reading");
        drop(second);
        assert!(allowed(), "the last one puts the questions back");
    }

    /// Against the real login keychain, by hand: `cargo test -p agency-adapters -- --ignored
    /// the_login_keychain`. It makes, finds and removes one item with a random name, and asks for nothing.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn the_login_keychain_keeps_finds_and_forgets_an_item() {
        let keychain = macos::LoginKeychain::under(SERVICE);
        let name = format!("test/{}", AccountKey::generate().public().fingerprint());
        assert_eq!(keychain.has(&name), Ok(false));
        keychain.put(&name, b"seed").unwrap();
        assert_eq!(keychain.has(&name), Ok(true));
        keychain.delete(&name).unwrap();
        assert_eq!(keychain.has(&name), Ok(false));
    }
}
