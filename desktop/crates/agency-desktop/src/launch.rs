//! How the app was asked to start, read from its arguments without touching a window.
use std::ffi::OsString;

pub const USAGE: &str = "usage: agency-desktop [--smoke]";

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
}
