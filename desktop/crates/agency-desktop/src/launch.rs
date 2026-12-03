//! How the app was asked to start, read from its arguments without touching a window.
use desktop_inbox::AccountKey;
use desktop_words::Words;
use std::ffi::{OsStr, OsString};

pub const USAGE: &str = "usage: agency-desktop [--smoke | --development-node ADDRESS [--language en|ja] [--appearance light|dark] [--development-account ID]]";

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Mode {
    Normal,
    /// Open the window, wait until a frame has been drawn and shown, and exit 0.
    Smoke,
    /// Explicit disposable-node discovery; it supplies no credentials or sign-in.
    Development {
        address: String,
        words: Words,
        /// Stands in for the sign-in step: the account whose inbox is read. Without it only discovery runs.
        account: Option<AccountKey>,
        /// Light or dark regardless of the system's, so that hosted captures show both; None follows the system.
        is_dark: Option<bool>,
    },
}

impl Mode {
    pub fn from_args(args: impl IntoIterator<Item = OsString>) -> Result<Self, &'static str> {
        let args: Vec<OsString> = args.into_iter().collect();
        match args.as_slice() {
            [] => Ok(Self::Normal),
            [flag] if flag == "--smoke" => Ok(Self::Smoke),
            [flag, address, options @ ..] if flag == "--development-node" => {
                Self::development(address, options)
            }
            _ => Err(USAGE),
        }
    }

    /// Each option at most once, in any order.
    fn development(address: &OsStr, options: &[OsString]) -> Result<Self, &'static str> {
        let address = address
            .to_str()
            .filter(|address| !address.is_empty())
            .ok_or(USAGE)?;
        let mut words = None;
        let mut account = None;
        let mut is_dark = None;
        for pair in options.chunks(2) {
            let [flag, value] = pair else {
                return Err(USAGE);
            };
            let value = value.to_str().ok_or(USAGE)?;
            if flag == "--language" && words.is_none() {
                words = Some(match value {
                    "en" => Words::English,
                    "ja" => Words::Japanese,
                    _ => return Err(USAGE),
                });
            } else if flag == "--appearance" && is_dark.is_none() {
                is_dark = Some(match value {
                    "light" => false,
                    "dark" => true,
                    _ => return Err(USAGE),
                });
            } else if flag == "--development-account" && account.is_none() {
                account = Some(AccountKey::new(address, value).map_err(|_| USAGE)?);
            } else {
                return Err(USAGE);
            }
        }
        Ok(Self::Development {
            address: address.to_owned(),
            words: words.unwrap_or(Words::English),
            account,
            is_dark,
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
                account: None,
                is_dark: None,
            })
        );
        assert_eq!(
            mode(&["--development-node", address, "--language", "ja"]),
            Ok(Mode::Development {
                address: address.into(),
                words: Words::Japanese,
                account: None,
                is_dark: None,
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

    #[test]
    fn a_development_account_is_a_valid_id_given_once_with_the_node() {
        use desktop_inbox::AccountKey;
        use desktop_words::Words;
        let address = "http://127.0.0.1:4711";
        let alice = AccountKey::new(address, "alice").unwrap();
        for args in [
            vec![
                "--development-node",
                address,
                "--development-account",
                "alice",
                "--language",
                "ja",
            ],
            vec![
                "--development-node",
                address,
                "--language",
                "ja",
                "--development-account",
                "alice",
            ],
        ] {
            assert_eq!(
                mode(&args),
                Ok(Mode::Development {
                    address: address.into(),
                    words: Words::Japanese,
                    account: Some(alice.clone()),
                    is_dark: None,
                })
            );
        }
        assert_eq!(
            mode(&["--development-node", address, "--appearance", "dark"]),
            Ok(Mode::Development {
                address: address.into(),
                words: Words::English,
                account: None,
                is_dark: Some(true),
            })
        );
        for args in [
            vec!["--development-node", address, "--development-account"],
            vec![
                "--development-node",
                address,
                "--development-account",
                "Alice",
            ],
            vec!["--development-node", address, "--development-account", ""],
            vec![
                "--development-node",
                "http://example.com",
                "--development-account",
                "alice",
            ],
            vec![
                "--development-node",
                address,
                "--development-account",
                "alice",
                "--development-account",
                "bob",
            ],
            vec![
                "--development-node",
                address,
                "--language",
                "en",
                "--language",
                "ja",
            ],
            vec!["--development-account", "alice"],
            vec!["--development-node", address, "--appearance", "sepia"],
            vec![
                "--development-node",
                address,
                "--appearance",
                "dark",
                "--appearance",
                "dark",
            ],
        ] {
            assert_eq!(mode(&args), Err(USAGE), "{args:?}");
        }
    }
}
