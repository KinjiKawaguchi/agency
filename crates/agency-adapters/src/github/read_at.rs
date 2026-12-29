//! When something was read from GitHub, and how old that makes it.
use agency_core::ports::Clock;
use agency_proto::clock::OffsetDateTime;
use std::time::{Duration, Instant};

/// When a read began, by two clocks. The monotonic one cannot be set, but on macOS it may stand still while the
/// machine sleeps; the node's clock counts the sleep, but can be set back. An age is the longer of the two, so that
/// a read is never dated after what the node's clock said when it began: a day is entered from it only if the read
/// began after the day ended. A clock set back while the machine also slept can still tell it younger than it is.
#[derive(Clone, Copy)]
pub(super) struct ReadAt {
    monotonic: Instant,
    wall: OffsetDateTime,
}

impl ReadAt {
    pub(super) fn now(clock: &dyn Clock) -> Self {
        Self {
            monotonic: Instant::now(),
            wall: clock.now(),
        }
    }

    pub(super) fn age(&self, clock: &dyn Clock) -> Duration {
        let wall = Duration::try_from(clock.now() - self.wall).unwrap_or_default();
        self.monotonic.elapsed().max(wall)
    }
}
