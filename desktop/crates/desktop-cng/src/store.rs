//! The keys of the platform provider of CNG as the `KeyStore` port of `desktop-decide`: open a key by its name, make a
//! key that never replaces one, and delete one the app made and refused.
use crate::key::{CngKey, NotCreated};
use crate::status;
use desktop_decide::{HeldKey, KeyStore, QualifiedMachine, StoreFailure};

/// The app's keys in the platform provider. The app gets one only on a machine whose qualification is recorded.
pub struct CngStore(());

impl CngStore {
    /// The store of the app, on a machine whose record was read.
    pub fn on(_: QualifiedMachine) -> Self {
        Self(())
    }

    /// The store of the qualification run, which makes the record and so has none yet. Nothing else may call it
    /// (`tests/key_paths.rs`).
    pub fn for_qualification() -> Self {
        Self(())
    }
}

fn held(key: CngKey) -> HeldKey<CngKey> {
    let facts = key.facts();
    let public = key.public_key();
    HeldKey { key, public, facts }
}

/// What the status of a failed step says to the app: the name has a key already, there is none under the name, or
/// anything else.
fn failure(error: NotCreated) -> StoreFailure {
    if error.status == status::NTE_EXISTS {
        StoreFailure::Exists
    } else if status::is_key_missing(error.status) {
        StoreFailure::Missing
    } else {
        StoreFailure::Failed
    }
}

impl KeyStore for CngStore {
    type Key = CngKey;

    fn open(&mut self, reference: &str) -> Result<HeldKey<CngKey>, StoreFailure> {
        CngKey::open(reference).map(held).map_err(failure)
    }

    fn create(&mut self, reference: &str) -> Result<HeldKey<CngKey>, StoreFailure> {
        CngKey::make_new(reference).map(held).map_err(failure)
    }

    fn delete(&mut self, reference: &str) {
        if let Ok(mut key) = CngKey::open(reference) {
            key.delete();
        }
    }
}
