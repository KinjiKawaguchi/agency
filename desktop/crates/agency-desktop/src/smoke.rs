//! `--smoke`: the deadline, and what the run says on standard error, so that a start that fails shows how far it got.
use std::{
    sync::OnceLock,
    time::{Duration, Instant},
};

/// How long `--smoke` may take to open its window and show a frame.
pub const DEADLINE: Duration = Duration::from_secs(30);

static STARTED: OnceLock<Instant> = OnceLock::new();

/// GPUI's own log lines, information and above, on standard error.
struct StandardError;

impl log::Log for StandardError {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            say(&format!(
                "{} {}: {}",
                record.level(),
                record.target(),
                record.args()
            ));
        }
    }

    fn flush(&self) {}
}

static LOG: StandardError = StandardError;

/// Starts the clock and the log, and ends the process with status 1 once the deadline passes.
pub fn start() {
    STARTED.get_or_init(Instant::now);
    if log::set_logger(&LOG).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    say("starting");
    std::thread::spawn(|| {
        std::thread::sleep(DEADLINE);
        say(&format!(
            "no frame was shown within {} seconds",
            DEADLINE.as_secs()
        ));
        std::process::exit(1);
    });
}

/// One line on standard error, with the time since the start.
pub fn say(what: &str) {
    let elapsed = STARTED
        .get()
        .map_or(0, |started| started.elapsed().as_millis());
    eprintln!("agency-desktop --smoke [{elapsed} ms]: {what}");
}
