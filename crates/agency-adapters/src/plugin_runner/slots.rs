//! Who may call now: one call of a plugin at a time, and at most `MAX_CALLS` calls at once (`spec/PluginSlots.tla`
//! is the model of this). A call takes its plugin's turn first and a slot second, so a call waiting for its plugin's
//! turn holds no slot; both are given back only when the call has ended, its group stopped and its command reaped.
use agency_proto::Id;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::{OwnedMutexGuard, OwnedSemaphorePermit, Semaphore};

/// Calls at once, of all plugins.
pub(super) const MAX_CALLS: usize = 4;

pub(super) struct Slots {
    all: Arc<Semaphore>,
    turns: Mutex<HashMap<Id, Arc<tokio::sync::Mutex<()>>>>,
}

/// Held for the whole of one call. Dropping it gives back the slot, then the plugin's turn.
pub(super) struct Held {
    _slot: OwnedSemaphorePermit,
    _turn: OwnedMutexGuard<()>,
}

impl Slots {
    pub fn new() -> Self {
        Self::with_calls(MAX_CALLS)
    }

    fn with_calls(calls: usize) -> Self {
        Self {
            all: Arc::new(Semaphore::new(calls)),
            turns: Mutex::new(HashMap::new()),
        }
    }

    /// Waits for `plugin`'s turn, then for a slot.
    pub async fn take(&self, plugin: &Id) -> Held {
        let turn = {
            let mut turns = self
                .turns
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            Arc::clone(turns.entry(plugin.clone()).or_default())
        };
        let turn = turn.lock_owned().await;
        let slot = Arc::clone(&self.all)
            .acquire_owned()
            .await
            .expect("the semaphore is never closed");
        Held {
            _slot: slot,
            _turn: turn,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_plugin_waits_for_its_own_turn_and_then_for_a_slot() {
        let slots = Slots::with_calls(1);
        let a = Id::parse("a").unwrap();
        let b = Id::parse("b").unwrap();
        let held = slots.take(&a).await;
        let quick = std::time::Duration::from_millis(50);
        assert!(
            tokio::time::timeout(quick, slots.take(&a)).await.is_err(),
            "a second call of a waits for the first"
        );
        assert!(
            tokio::time::timeout(quick, slots.take(&b)).await.is_err(),
            "b waits for the one slot"
        );
        drop(held);
        let b_held = tokio::time::timeout(quick, slots.take(&b)).await.unwrap();
        drop(b_held);
        tokio::time::timeout(quick, slots.take(&a)).await.unwrap();
    }
}
