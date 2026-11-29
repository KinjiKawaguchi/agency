//! Root keys (`RootKeys`) and sequencer keys (`SequencerKeys`) in memory.
use std::sync::Mutex;

/// Sequencer keys in memory, for tests: each signature is counted. It never asks anyone, as the port says.
#[derive(Default)]
pub struct MemorySequencerKeys {
    keys: Mutex<Vec<(agency_proto::Id, agency_proto::AccountKey)>>,
    signed: std::sync::atomic::AtomicUsize,
}

impl MemorySequencerKeys {
    /// How many marks it made.
    pub fn signed(&self) -> usize {
        self.signed.load(std::sync::atomic::Ordering::Relaxed)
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
        let keys = self.keys.lock().unwrap();
        let (_, secret) = keys
            .iter()
            .find(|(one, secret)| one == org && &secret.public() == key)
            .ok_or("no such sequencer key here")?;
        self.signed
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(secret.sign(message))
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
    prompts: Vec<String>,
    is_needing_recovery: bool,
    /// Stands for a locked keychain: it may hold the keys but says nothing for sure, and signs nothing.
    is_locked: bool,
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

    /// Makes signing ask for presence, as a keychain does.
    pub fn ask_presence(&self, is_asking: bool) {
        self.state.lock().unwrap().is_asking = is_asking;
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
        if state.is_asking {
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

    fn with_signer(
        &self,
        org: &agency_proto::Id,
        key: &agency_proto::PublicKey,
        purpose: &str,
        work: &mut dyn FnMut(&agency_core::ports::RootSigner) -> Result<(), String>,
    ) -> Result<(), String> {
        let secret = {
            let mut state = self.state.lock().unwrap();
            if state.is_asking {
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
}
