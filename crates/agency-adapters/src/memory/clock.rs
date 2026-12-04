//! A clock that moves only when told to, and randomness that counts.
use agency_core::ports::{Clock, Random};
use agency_proto::clock;
use agency_proto::clock::{Duration, OffsetDateTime, UtcOffset};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// A clock that stays where it is until `advance` or `set`.
#[derive(Clone)]
pub struct ManualClock(Arc<Mutex<OffsetDateTime>>, Arc<Mutex<UtcOffset>>);

impl ManualClock {
    pub fn at(raw: &str) -> Self {
        Self(
            Arc::new(Mutex::new(clock::parse(raw).expect("an RFC 3339 time"))),
            Arc::new(Mutex::new(UtcOffset::UTC)),
        )
    }

    /// Puts the clock in a time zone, UTC until it is set (the days of the delivery reports are its days).
    pub fn set_utc_offset(&self, offset: UtcOffset) {
        *self
            .1
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = offset;
    }

    pub fn advance(&self, by: Duration) {
        let mut now = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *now += by;
    }

    pub fn set(&self, raw: &str) {
        *self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) =
            clock::parse(raw).expect("an RFC 3339 time");
    }
}

impl Clock for ManualClock {
    fn now(&self) -> OffsetDateTime {
        *self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn utc_offset(&self) -> UtcOffset {
        *self
            .1
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The wall clock's wait, not this clock's: a test that bounds a wait for an answer waits in real time.
    fn sleep(&self, wait: std::time::Duration) -> futures_util::future::BoxFuture<'static, ()> {
        Box::pin(tokio::time::sleep(wait))
    }
}

/// Distinct, predictable 16-byte values: a counter in the last 8 bytes. Not random; tests only.
#[derive(Default)]
pub struct CountingRandom(AtomicU64);

impl Random for CountingRandom {
    fn bytes16(&self) -> [u8; 16] {
        let next = self.0.fetch_add(1, Ordering::Relaxed) + 1;
        let mut bytes = [0u8; 16];
        bytes[8..].copy_from_slice(&next.to_be_bytes());
        bytes
    }
}
