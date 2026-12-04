//! What the app says on standard error while it is checked: GPUI's own log lines, each with the time since the start,
//! so that a run that does not draw shows what the renderer did (a frame dropped for a window that changed size, say).
use std::{sync::OnceLock, time::Instant};

static STARTED: OnceLock<Instant> = OnceLock::new();

/// Milliseconds since the log was started, or 0 before.
pub fn elapsed_ms() -> u128 {
    STARTED
        .get()
        .map_or(0, |started| started.elapsed().as_millis())
}

/// GPUI's own log lines, information and above.
struct StandardError;

impl log::Log for StandardError {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            eprintln!(
                "agency-desktop [{} ms]: {} {}: {}",
                elapsed_ms(),
                record.level(),
                record.target(),
                record.args()
            );
        }
    }

    fn flush(&self) {}
}

static LOG: StandardError = StandardError;

/// Starts the clock and puts GPUI's log on standard error, once.
pub fn start() {
    STARTED.get_or_init(Instant::now);
    if log::set_logger(&LOG).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
}
