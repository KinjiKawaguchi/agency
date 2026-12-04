//! `--smoke`: the deadline, and what the run says on standard error, so that a start that fails shows how far it got.
use crate::standard_error;
use std::time::Duration;

/// How long `--smoke` may take to open its window and show a frame.
pub const DEADLINE: Duration = Duration::from_secs(30);

/// Starts the clock and the log, and ends the process with status 1 once the deadline passes.
pub fn start() {
    standard_error::start();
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
    eprintln!(
        "agency-desktop --smoke [{} ms]: {what}",
        standard_error::elapsed_ms()
    );
}
