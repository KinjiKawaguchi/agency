//! How the app was asked to start, read from its arguments without touching a window.
use desktop_words::Words;
use std::ffi::OsString;

pub const USAGE: &str =
    "usage: agency-desktop [--smoke | --development-node ADDRESS [--language en|ja]]";

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Mode {
    Normal,
    /// Open the window, wait until a frame has been drawn and shown, and exit 0.
    Smoke,
    /// Explicit disposable-node discovery; it supplies no credentials or sign-in.
    Development {
        address: String,
        words: Words,
    },
}

impl Mode {
    pub fn from_args(args: impl IntoIterator<Item = OsString>) -> Result<Self, &'static str> {
        let args: Vec<OsString> = args.into_iter().collect();
        match args.as_slice() {
            [] => Ok(Self::Normal),
            [flag] if flag == "--smoke" => Ok(Self::Smoke),
            [flag, address] if flag == "--development-node" => {
                Self::development(address, Words::English)
            }
            [flag, address, language, locale]
                if flag == "--development-node" && language == "--language" =>
            {
                let words = match locale.to_str() {
                    Some("en") => Words::English,
                    Some("ja") => Words::Japanese,
                    _ => return Err(USAGE),
                };
                Self::development(address, words)
            }
            _ => Err(USAGE),
        }
    }

    fn development(address: &std::ffi::OsStr, words: Words) -> Result<Self, &'static str> {
        let address = address
            .to_str()
            .filter(|address| !address.is_empty())
            .ok_or(USAGE)?;
        Ok(Self::Development {
            address: address.to_owned(),
            words,
        })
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

    #[test]
    fn development_discovery_requires_its_own_explicit_mode_and_known_language() {
        use desktop_words::Words;
        let address = "http://127.0.0.1:4711";
        assert_eq!(
            mode(&["--development-node", address]),
            Ok(Mode::Development {
                address: address.into(),
                words: Words::English,
            })
        );
        assert_eq!(
            mode(&["--development-node", address, "--language", "ja"]),
            Ok(Mode::Development {
                address: address.into(),
                words: Words::Japanese,
            })
        );
        for args in [
            vec!["--development-node"],
            vec!["--development-node", ""],
            vec!["--development-node", address, "--language", "fr"],
            vec!["--smoke", "--development-node", address],
            vec!["--development-node", address, "--smoke"],
            vec!["--language", "ja"],
        ] {
            assert_eq!(mode(&args), Err(USAGE));
        }
    }
}
