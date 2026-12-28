//! How the app was asked to start, read from its arguments without touching a window.
use desktop_client::NodeOrigin;
use desktop_inbox::AccountKey;
use desktop_words::Words;
use std::ffi::{OsStr, OsString};

pub const USAGE: &str = "usage: agency-desktop [--smoke | --node ADDRESS [--language en|ja] [--appearance light|dark] | --development-node ADDRESS [--language en|ja] [--appearance light|dark] [--development-account ID]]";

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Mode {
    Normal,
    /// Open the window, wait until a frame has been drawn and shown, and exit 0.
    Smoke,
    /// A node the person signs in to through the system browser and reads the inbox of.
    Node {
        origin: NodeOrigin,
        words: Words,
        /// Light or dark regardless of the system's, so that hosted captures show both; None follows the system.
        is_dark: Option<bool>,
    },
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
            [flag, address, options @ ..] if flag == "--node" => Self::node(address, options),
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
        let chosen = Options::read(options, true)?;
        let account = chosen
            .account
            .map(|id| AccountKey::new(address, &id).map_err(|_| USAGE))
            .transpose()?;
        Ok(Self::Development {
            address: address.to_owned(),
            words: chosen.words.unwrap_or(Words::English),
            account,
            is_dark: chosen.is_dark,
        })
    }

    /// A node the person signs in to: only its address is given, and the options that are not about an account.
    fn node(address: &OsStr, options: &[OsString]) -> Result<Self, &'static str> {
        let origin = address
            .to_str()
            .and_then(|address| NodeOrigin::new(address).ok())
            .ok_or(USAGE)?;
        let chosen = Options::read(options, false)?;
        Ok(Self::Node {
            origin,
            words: chosen.words.unwrap_or(Words::English),
            is_dark: chosen.is_dark,
        })
    }
}

/// The options both modes with a node share, each at most once.
pub(crate) struct Options {
    pub(crate) words: Option<Words>,
    pub(crate) is_dark: Option<bool>,
    account: Option<String>,
}

impl Options {
    pub(crate) fn read(options: &[OsString], takes_account: bool) -> Result<Self, &'static str> {
        let mut chosen = Self {
            words: None,
            is_dark: None,
            account: None,
        };
        for pair in options.chunks(2) {
            let [flag, value] = pair else {
                return Err(USAGE);
            };
            let value = value.to_str().ok_or(USAGE)?;
            if flag == "--language" && chosen.words.is_none() {
                chosen.words = Some(match value {
                    "en" => Words::English,
                    "ja" => Words::Japanese,
                    _ => return Err(USAGE),
                });
            } else if flag == "--appearance" && chosen.is_dark.is_none() {
                chosen.is_dark = Some(match value {
                    "light" => false,
                    "dark" => true,
                    _ => return Err(USAGE),
                });
            } else if takes_account && flag == "--development-account" && chosen.account.is_none() {
                chosen.account = Some(value.to_owned());
            } else {
                return Err(USAGE);
            }
        }
        Ok(chosen)
    }
}

#[cfg(test)]
mod tests {
    use super::{Mode, NodeOrigin, USAGE};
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

    #[cfg(not(feature = "capture-fixtures"))]
    #[test]
    fn a_build_without_the_capture_feature_has_no_flag_of_a_capture() {
        let address = "http://127.0.0.1:4711";
        for args in [
            vec![
                "--development-node",
                address,
                "--development-account",
                "alice",
                "--development-signer",
            ],
            vec!["--development-signer"],
            vec!["--development-node", address, "--development-signer"],
            vec!["--capture-ended", "page", "closed"],
            vec!["--capture-ended", "decision", "open", "--language", "ja"],
        ] {
            assert_eq!(mode(&args), Err(USAGE), "{args:?}");
        }
    }

    #[test]
    fn a_node_to_sign_in_to_takes_a_valid_address_and_the_shared_options_and_no_account() {
        use desktop_words::Words;
        let address = "https://home.example.com";
        let origin = NodeOrigin::new(address).unwrap();
        assert_eq!(
            mode(&["--node", address]),
            Ok(Mode::Node {
                origin: origin.clone(),
                words: Words::English,
                is_dark: None,
            })
        );
        assert_eq!(
            mode(&[
                "--node",
                address,
                "--appearance",
                "dark",
                "--language",
                "ja"
            ]),
            Ok(Mode::Node {
                origin,
                words: Words::Japanese,
                is_dark: Some(true),
            })
        );
        for args in [
            vec!["--node"],
            vec!["--node", ""],
            vec!["--node", "not an address"],
            vec!["--node", "http://home.example.com"],
            vec!["--node", "https://home.example.com/path"],
            vec!["--node", address, "--development-account", "alice"],
            vec!["--node", address, "--language"],
            vec!["--node", address, "--language", "ja", "--language", "en"],
            vec!["--node", address, "--smoke"],
            vec!["--smoke", "--node", address],
        ] {
            assert_eq!(mode(&args), Err(USAGE), "{args:?}");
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
