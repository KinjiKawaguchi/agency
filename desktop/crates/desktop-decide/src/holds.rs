//! Which pairs are in use by this process: a page that asks with the pair's key, or a run that forgets it. One holder at a
//! time, so a key is never deleted under a page that is about to ask with it, and a page never opens on a key that a run is
//! about to delete. The hold is a value: it lasts as long as the backend or the run that took it, and ends when that is
//! dropped, however it ends.
use crate::keys::KeyScope;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};

/// The pairs held now. Clones share one set.
#[derive(Clone, Debug, Default)]
pub struct Holds(Arc<Mutex<BTreeSet<KeyScope>>>);

/// A pair held by its owner until it is dropped.
#[derive(Debug)]
pub struct Hold {
    holds: Holds,
    scope: KeyScope,
}

impl Holds {
    /// Takes the pair, or says `None` when something holds it.
    pub fn claim(&self, scope: &KeyScope) -> Option<Hold> {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.insert(scope.clone()).then(|| Hold {
            holds: self.clone(),
            scope: scope.clone(),
        })
    }

    /// Whether something holds the pair.
    pub fn is_held(&self, scope: &KeyScope) -> bool {
        let held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.contains(scope)
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        let mut held = self.holds.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.remove(&self.scope);
    }
}
