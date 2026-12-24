//! What GitHub said of one thing that is not a repository's pull requests (the issues, requests and releases of a
//! review of progress, how far a tag is behind the default branch), kept so that a review asked for again neither
//! spends the rate limit nor waits, as `cache.rs` does for the pull requests:
//!
//! - what is younger than `fresh_for` is served as it is;
//! - what is older, up to `stale_for`, is served at once too, and a read that replaces it starts in the background;
//! - only when nothing usable is kept does a question wait, for at most the time it is given, and then it fails with
//!   `STILL_BEING_READ`: the read goes on, for the next question;
//! - one read at a time for a thing: a question that finds it under way waits for it.
//!
//! Nothing is written to disk, and a failed read is never kept.
use super::read_at::ReadAt;
use agency_core::ports::{Clock, DeliveryError, STILL_BEING_READ};
use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::watch;

/// The outcome of a read that is under way, which everyone waiting for it shares.
type Outcome<T> = Option<Result<Arc<T>, String>>;

struct Slot<T> {
    kept: Mutex<Option<(ReadAt, Arc<T>)>>,
    flight: Mutex<Option<watch::Receiver<Outcome<T>>>>,
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self {
            kept: Mutex::new(None),
            flight: Mutex::new(None),
        }
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// More things than this and the ones that are too old to serve are forgotten.
const MOST_SLOTS: usize = 512;

pub(super) struct Memo<T> {
    fresh_for: Duration,
    stale_for: Duration,
    clock: Arc<dyn Clock>,
    slots: Mutex<HashMap<String, Arc<Slot<T>>>>,
}

impl<T: Send + Sync + 'static> Memo<T> {
    pub(super) fn new(fresh_for: Duration, stale_for: Duration, clock: Arc<dyn Clock>) -> Self {
        Self {
            fresh_for,
            stale_for,
            clock,
            slots: Mutex::default(),
        }
    }

    fn slot(&self, key: &str) -> Arc<Slot<T>> {
        let mut slots = locked(&self.slots);
        if slots.len() >= MOST_SLOTS && !slots.contains_key(key) {
            let stale_for = self.stale_for;
            slots.retain(|_, slot| {
                let young = locked(&slot.kept)
                    .as_ref()
                    .is_some_and(|(at, _)| at.age(&*self.clock) < stale_for);
                let reading = locked(&slot.flight)
                    .as_ref()
                    .is_some_and(|rx| rx.borrow().is_none());
                young || reading
            });
        }
        slots.entry(key.to_owned()).or_default().clone()
    }

    /// Starts `read` unless a read is under way, and returns what waits for its outcome.
    fn start<F>(&self, slot: &Arc<Slot<T>>, read: F) -> watch::Receiver<Outcome<T>>
    where
        F: Future<Output = Result<T, DeliveryError>> + Send + 'static,
    {
        let mut flight = locked(&slot.flight);
        if let Some(under_way) = flight.as_ref().filter(|rx| rx.borrow().is_none()) {
            return under_way.clone();
        }
        let (tell, receiver) = watch::channel(None);
        *flight = Some(receiver.clone());
        let (slot, at) = (slot.clone(), ReadAt::now(&*self.clock));
        tokio::spawn(async move {
            let outcome = read.await.map(|value| {
                let value = Arc::new(value);
                *locked(&slot.kept) = Some((at, value.clone()));
                value
            });
            let _ = tell.send(Some(outcome.map_err(|error| error.0)));
        });
        receiver
    }

    /// What is known of the thing under `key`: kept, or read by `read` (made again for each read), waiting at most
    /// `wait` for a read that has to be made.
    pub(super) async fn get<F, Fut>(
        &self,
        key: &str,
        wait: Duration,
        read: F,
    ) -> Result<Arc<T>, DeliveryError>
    where
        F: Fn() -> Fut,
        Fut: Future<Output = Result<T, DeliveryError>> + Send + 'static,
    {
        let deadline = Instant::now() + wait;
        let slot = self.slot(key);
        let kept = locked(&slot.kept).clone();
        if let Some((at, value)) = kept {
            let age = at.age(&*self.clock);
            if age < self.fresh_for {
                return Ok(value);
            }
            if age < self.stale_for {
                self.start(&slot, read());
                return Ok(value);
            }
        }
        let mut outcome = self.start(&slot, read());
        let left = deadline.saturating_duration_since(Instant::now());
        let finished = tokio::time::timeout(left, outcome.wait_for(Option::is_some)).await;
        let result = match &finished {
            Ok(Ok(done)) => match (*done).clone() {
                Some(Ok(value)) => Ok(value),
                Some(Err(reason)) => Err(DeliveryError(reason)),
                None => Err(DeliveryError(STILL_BEING_READ.into())),
            },
            _ => Err(DeliveryError(STILL_BEING_READ.into())),
        };
        drop(finished);
        result
    }
}
