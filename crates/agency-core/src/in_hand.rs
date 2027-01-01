//! What this process is handing to a team's runtime now. The store keeps a mark beside the id of such a thing from
//! before the runtime is asked until the answer is settled; while it is in hand here a copy is told to come again, and a
//! mark of something that no process has in hand is one whose hand-over was cut short.
use agency_proto::EnvelopeId;
use std::collections::HashSet;
use std::sync::{Mutex, MutexGuard};

#[derive(Default)]
pub(crate) struct InHand(Mutex<HashSet<EnvelopeId>>);

/// One thing in hand, until this is dropped: also when the call that hands it over is dropped before its end.
pub(crate) struct Held<'a> {
    all: &'a InHand,
    id: EnvelopeId,
}

impl InHand {
    fn ids(&self) -> MutexGuard<'_, HashSet<EnvelopeId>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn holds(&self, id: &EnvelopeId) -> bool {
        self.ids().contains(id)
    }

    /// Takes `id` in hand, unless it is already. The guard is made only for an id taken here, since dropping one lets
    /// its id go.
    pub(crate) fn take(&self, id: &EnvelopeId) -> Option<Held<'_>> {
        let is_free = self.ids().insert(id.clone());
        is_free.then(|| Held {
            all: self,
            id: id.clone(),
        })
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.all.ids().remove(&self.id);
    }
}
