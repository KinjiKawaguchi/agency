//! Root keys (`RootKeys`) and sequencer keys (`SequencerKeys`) in memory.
use std::sync::Mutex;

/// Sequencer keys in memory, for tests: each signature is counted. It never asks anyone, as the port says.
#[derive(Default)]
pub struct MemorySequencerKeys {
    keys: Mutex<Vec<(agency_proto::Id, agency_proto::AccountKey)>>,
    signed: std::sync::atomic::AtomicUsize,
    /// Stands for a keychain that would ask before giving a key: reading says why it does not, at once.
    unreadable: Mutex<Option<String>>,
    /// Stands for a key that is found readable and then fails to sign.
    sign_failure: Mutex<Option<String>>,
    /// What this store says of where a key it does not hold may be.
    absence_hint: Mutex<String>,
    /// Stands for a signature that waits (a keychain that is being answered): the mark that is in it holds the org's versions.
    gate: (Mutex<SigningGate>, std::sync::Condvar),
}

#[derive(Default)]
struct SigningGate {
    is_held: bool,
    waiting: usize,
}

impl MemorySequencerKeys {
    /// How many marks it made.
    pub fn signed(&self) -> usize {
        self.signed.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// How many keys it holds.
    pub fn count(&self) -> usize {
        self.keys.lock().unwrap().len()
    }

    /// Makes `check_readable` fail with `why` (the keychain would ask), or pass again with `None`. Signing is not touched:
    /// what finds out that a key cannot be read is the check, and a test sees whether it was made.
    pub fn set_unreadable(&self, why: Option<&str>) {
        *self.unreadable.lock().unwrap() = why.map(str::to_owned);
    }

    /// Makes every signature wait until `release_signing`.
    pub fn hold_signing(&self) {
        self.gate.0.lock().unwrap().is_held = true;
    }

    /// Lets the signatures that wait go on.
    pub fn release_signing(&self) {
        self.gate.0.lock().unwrap().is_held = false;
        self.gate.1.notify_all();
    }

    /// How many signatures wait now.
    pub fn waiting(&self) -> usize {
        self.gate.0.lock().unwrap().waiting
    }

    /// Makes the store say `hint` when a key is not held.
    pub fn set_absence_hint(&self, hint: &str) {
        *self.absence_hint.lock().unwrap() = hint.to_owned();
    }

    /// Makes signing fail with `why` after the key was found readable, or work again with `None`.
    pub fn set_sign_failure(&self, why: Option<&str>) {
        *self.sign_failure.lock().unwrap() = why.map(str::to_owned);
    }
}

impl agency_core::ports::SequencerKeys for MemorySequencerKeys {
    fn create(&self, org: &agency_proto::Id) -> Result<agency_proto::PublicKey, String> {
        let key = agency_proto::AccountKey::generate();
        let public = key.public();
        self.keys.lock().unwrap().push((org.clone(), key));
        Ok(public)
    }

    fn holds(&self, org: &agency_proto::Id, key: &agency_proto::PublicKey) -> bool {
        self.keys
            .lock()
            .unwrap()
            .iter()
            .any(|(one, secret)| one == org && &secret.public() == key)
    }

    fn sign(
        &self,
        org: &agency_proto::Id,
        key: &agency_proto::PublicKey,
        message: &[u8],
    ) -> Result<String, String> {
        {
            let mut gate = self.gate.0.lock().unwrap();
            gate.waiting += 1;
            while gate.is_held {
                gate = self.gate.1.wait(gate).unwrap();
            }
            gate.waiting -= 1;
        }
        if let Some(why) = self.sign_failure.lock().unwrap().clone() {
            return Err(why);
        }
        let keys = self.keys.lock().unwrap();
        let (_, secret) = keys
            .iter()
            .find(|(one, secret)| one == org && &secret.public() == key)
            .ok_or("no such sequencer key here")?;
        self.signed
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(secret.sign(message))
    }

    fn remove(&self, org: &agency_proto::Id, key: &agency_proto::PublicKey) -> Result<(), String> {
        self.keys
            .lock()
            .unwrap()
            .retain(|(one, secret)| !(one == org && &secret.public() == key));
        Ok(())
    }

    fn archive(
        &self,
        org: &agency_proto::Id,
        key: &agency_proto::PublicKey,
        name: &str,
    ) -> Result<String, String> {
        if !self.holds(org, key) {
            return Err(format!("no sequencer key of {org} here"));
        }
        self.remove(org, key)?;
        Ok(format!("memory archive {name}"))
    }

    fn check_readable(
        &self,
        _org: &agency_proto::Id,
        _key: &agency_proto::PublicKey,
    ) -> Result<(), String> {
        self.unreadable.lock().unwrap().clone().map_or(Ok(()), Err)
    }

    fn absence_hint(&self) -> String {
        self.absence_hint.lock().unwrap().clone()
    }
}

/// Root keys in memory for tests: made from a seed and a counter, so they repeat; signing can be
/// refused (as the owner declining a presence prompt), and each signature is counted.
#[derive(Default)]
pub struct MemoryRootKeys {
    state: Mutex<MemoryRootKeysState>,
}

#[derive(Default)]
struct MemoryRootKeysState {
    /// Without a seed, keys are random.
    seed: Option<u8>,
    made: u8,
    keys: Vec<(agency_proto::Id, agency_proto::AccountKey)>,
    is_refusing: bool,
    signed: usize,
    /// Stands for a keychain: signing asks for presence, and each prompt's words are kept.
    is_asking: bool,
    is_prompting_on_screen: bool,
    gate: Option<std::sync::mpsc::Receiver<()>>,
    prompts: Vec<String>,
    is_needing_recovery: bool,
    /// Stands for a locked keychain: it may hold the keys but says nothing for sure, and signs nothing.
    is_locked: bool,
    /// Stands for a file kept under a passphrase: a key made while this is on asks, and no other does.
    is_sealing_new: bool,
    sealed: Vec<agency_proto::PublicKey>,
    /// The keys moved into an archive, with the archive's name.
    archived: Vec<(String, agency_proto::PublicKey)>,
}

impl MemoryRootKeys {
    /// Keys made from `seed` (and how many were made before), so a seeded node repeats them.
    pub fn seeded(seed: u8) -> Self {
        Self {
            state: Mutex::new(MemoryRootKeysState {
                seed: Some(seed),
                ..MemoryRootKeysState::default()
            }),
        }
    }

    /// Refuses every signature from now on, or stops refusing.
    pub fn refuse(&self, is_refusing: bool) {
        self.state.lock().unwrap().is_refusing = is_refusing;
    }

    /// Stands for a locked keychain.
    pub fn lock(&self, is_locked: bool) {
        self.state.lock().unwrap().is_locked = is_locked;
    }

    /// Stands for a keychain: keys made here cannot be copied out.
    pub fn need_recovery(&self, is_needing_recovery: bool) {
        self.state.lock().unwrap().is_needing_recovery = is_needing_recovery;
    }

    /// The secret of every root key made here, as `AccountKey::encoded` writes it: for a test that checks a
    /// secret is in no file a node writes.
    pub fn secrets(&self) -> Vec<String> {
        let state = self.state.lock().unwrap();
        state.keys.iter().map(|(_, key)| key.encoded()).collect()
    }

    /// How many signatures were made.
    pub fn signed(&self) -> usize {
        self.state.lock().unwrap().signed
    }

    /// Makes each key made from now on ask at each signing, as a key file kept under a passphrase does, while the keys
    /// made before keep signing without a question.
    pub fn seal_new_keys(&self, is_sealing: bool) {
        self.state.lock().unwrap().is_sealing_new = is_sealing;
    }

    /// Makes signing ask for presence, as a keychain does.
    pub fn ask_presence(&self, is_asking: bool) {
        self.state.lock().unwrap().is_asking = is_asking;
    }

    /// The keys moved into an archive so far, with each archive's name.
    pub fn archived(&self) -> Vec<(String, agency_proto::PublicKey)> {
        self.state.lock().unwrap().archived.clone()
    }

    /// Whether it can ask on the screen, as a keychain does.
    pub fn prompt_on_screen(&self, is_prompting: bool) {
        self.state.lock().unwrap().is_prompting_on_screen = is_prompting;
    }

    /// Keeps the next prompt on the screen until something is sent to what this answers (ten seconds at most).
    pub fn hold_next_prompt(&self) -> std::sync::mpsc::Sender<()> {
        let (answer, gate) = std::sync::mpsc::channel();
        self.state.lock().unwrap().gate = Some(gate);
        answer
    }

    /// The words of each presence prompt so far.
    pub fn prompts(&self) -> Vec<String> {
        self.state.lock().unwrap().prompts.clone()
    }
}

impl agency_core::ports::RootKeys for MemoryRootKeys {
    fn needs_recovery(&self) -> bool {
        self.state.lock().unwrap().is_needing_recovery
    }

    fn create(&self, org: &agency_proto::Id) -> Result<agency_proto::PublicKey, String> {
        let mut state = self.state.lock().unwrap();
        state.made = state.made.wrapping_add(1);
        let key = match state.seed {
            Some(byte) => {
                let mut seed = [byte; 32];
                seed[0] = 0xb0;
                seed[31] = state.made;
                agency_proto::AccountKey::from_seed(seed)
            }
            None => agency_proto::AccountKey::generate(),
        };
        let public = key.public();
        if state.is_sealing_new {
            state.sealed.push(public.clone());
        }
        state.keys.push((org.clone(), key));
        Ok(public)
    }

    fn holds(&self, org: &agency_proto::Id, key: &agency_proto::PublicKey) -> bool {
        let state = self.state.lock().unwrap();
        !state.is_locked
            && state
                .keys
                .iter()
                .any(|(one, kept)| one == org && &kept.public() == key)
    }

    fn may_hold(&self, org: &agency_proto::Id, key: &agency_proto::PublicKey) -> bool {
        let is_locked = self.state.lock().unwrap().is_locked;
        is_locked || self.holds(org, key)
    }

    fn sign(
        &self,
        org: &agency_proto::Id,
        key: &agency_proto::PublicKey,
        message: &[u8],
        purpose: &str,
    ) -> Result<String, String> {
        let mut state = self.state.lock().unwrap();
        if state.is_asking || state.sealed.contains(key) {
            state.prompts.push(purpose.to_owned());
        }
        if state.is_locked {
            return Err("the keychain is locked".into());
        }
        if state.is_refusing {
            return Err("the owner did not confirm".into());
        }
        let found = state
            .keys
            .iter()
            .find(|(one, kept)| one == org && &kept.public() == key);
        let signature = found
            .map(|(_, kept)| kept.sign(message))
            .ok_or_else(|| format!("no root key of {org} here"))?;
        state.signed += 1;
        Ok(signature)
    }

    fn needs_presence(&self) -> bool {
        self.state.lock().unwrap().is_asking
    }

    fn prompts_on_screen(&self) -> bool {
        self.state.lock().unwrap().is_prompting_on_screen
    }

    fn ask(
        &self,
        org: &agency_proto::Id,
        key: &agency_proto::PublicKey,
        purpose: &str,
    ) -> Result<agency_core::ports::AllowedSigner, String> {
        let gate = {
            let mut state = self.state.lock().unwrap();
            state.prompts.push(purpose.to_owned());
            state.gate.take()
        };
        if let Some(gate) = gate {
            gate.recv_timeout(std::time::Duration::from_secs(10))
                .map_err(|_| "nobody answered the prompt".to_owned())?;
        }
        let state = self.state.lock().unwrap();
        if state.is_refusing {
            return Err("the owner did not confirm".into());
        }
        let secret = state
            .keys
            .iter()
            .find(|(one, kept)| one == org && &kept.public() == key)
            .map(|(_, kept)| agency_proto::AccountKey::from_seed(kept.seed()))
            .ok_or_else(|| format!("no root key of {org} here"))?;
        Ok(Box::new(move |message: &[u8]| Ok(secret.sign(message))))
    }

    fn asks_for(&self, _org: &agency_proto::Id, key: &agency_proto::PublicKey) -> bool {
        let state = self.state.lock().unwrap();
        state.is_asking || state.sealed.contains(key)
    }

    fn with_signer(
        &self,
        org: &agency_proto::Id,
        key: &agency_proto::PublicKey,
        purpose: &str,
        work: &mut dyn FnMut(&agency_core::ports::RootSigner) -> Result<(), String>,
    ) -> Result<(), String> {
        let secret = {
            let mut state = self.state.lock().unwrap();
            if state.is_asking || state.sealed.contains(key) {
                state.prompts.push(purpose.to_owned());
            }
            if state.is_locked {
                return Err("the keychain is locked".into());
            }
            if state.is_refusing {
                return Err("the owner did not confirm".into());
            }
            let found = state
                .keys
                .iter()
                .find(|(one, kept)| one == org && &kept.public() == key);
            let (_, kept) = found.ok_or_else(|| format!("no root key of {org} here"))?;
            agency_proto::AccountKey::from_seed(kept.seed())
        };
        let signer = |message: &[u8]| {
            self.state.lock().unwrap().signed += 1;
            Ok(secret.sign(message))
        };
        work(&signer)
    }

    fn forget(&self, org: &agency_proto::Id, key: &agency_proto::PublicKey) -> Result<(), String> {
        let mut state = self.state.lock().unwrap();
        state
            .keys
            .retain(|(one, kept)| !(one == org && &kept.public() == key));
        Ok(())
    }

    fn archive(
        &self,
        org: &agency_proto::Id,
        key: &agency_proto::PublicKey,
        name: &str,
    ) -> Result<String, String> {
        let mut state = self.state.lock().unwrap();
        let before = state.keys.len();
        state
            .keys
            .retain(|(one, kept)| !(one == org && &kept.public() == key));
        if state.keys.len() == before {
            return Err(format!("no root key of {org} here"));
        }
        state.archived.push((name.to_owned(), key.clone()));
        Ok(format!("memory archive {name}"))
    }
}
