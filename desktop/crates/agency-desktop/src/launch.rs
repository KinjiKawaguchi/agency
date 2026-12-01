//! How the app was asked to start, read from its arguments without touching a window.
use std::{ffi::OsString, time::Duration};

pub const USAGE: &str = "usage: agency-desktop [--smoke]";
/// How long `--smoke` may take to open its window and show a frame.
pub const SMOKE_DEADLINE: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Normal,
    /// Open the window, wait until a frame has been drawn and shown, and exit 0.
    Smoke,
}

impl Mode {
    pub fn from_args(args: impl IntoIterator<Item = OsString>) -> Result<Self, &'static str> {
        let args: Vec<OsString> = args.into_iter().collect();
        match args.as_slice() {
            [] => Ok(Self::Normal),
            [flag] if flag == "--smoke" => Ok(Self::Smoke),
            _ => Err(USAGE),
        }
    }
}

/// Ends the process with status 1 once the deadline passes, whatever the window is doing.
pub fn fail_after(deadline: Duration, message: String) {
    std::thread::spawn(move || {
        std::thread::sleep(deadline);
        eprintln!("{message}");
        std::process::exit(1);
    });
}

#[cfg(test)]
mod tests {
    use super::{Mode, USAGE};
    use std::ffi::OsString;

    fn mode(args: &[&str]) -> Result<Mode, &'static str> {
        Mode::from_args(args.iter().map(OsString::from))
    }

    #[test]
    fn only_no_argument_or_smoke_starts_the_app() {
        assert_eq!(mode(&[]), Ok(Mode::Normal));
        assert_eq!(mode(&["--smoke"]), Ok(Mode::Smoke));
        assert_eq!(mode(&["--smoke", "--smoke"]), Err(USAGE));
        assert_eq!(mode(&["--smok"]), Err(USAGE));
        assert_eq!(mode(&["smoke"]), Err(USAGE));
    }

    #[cfg(windows)]
    #[test]
    fn the_windows_app_links_the_c_runtime_statically() {
        assert!(cfg!(target_feature = "crt-static"));
    }
}
