//! Asks for a root key's passphrase at the terminal, typed with no echo. The passphrase goes from the terminal into the
//! key file's own code and nowhere else: it is not printed, logged, kept in a file or an environment variable, or sent.
//!
//! Only a person at a terminal answers. A node that serves has none to ask (it holds a change that needs the passphrase
//! for `agency root-sign`), and a command with no terminal, such as one run by a service or from a pipe, is refused.
use agency_adapters::root_key_seal::Passphrase;
use agency_adapters::root_keys::Passphrases;
use agency_proto::Id;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether a key made in this process is kept under a passphrase (the command was given `--passphrase`).
static NEW_KEYS_HAVE_ONE: AtomicBool = AtomicBool::new(false);
/// Whether this process may ask anyone: not `agency serve`.
static MAY_ASK: AtomicBool = AtomicBool::new(true);

/// A key this command makes is kept under a passphrase asked for at the terminal (`--passphrase`).
pub fn keep_new_keys_under_a_passphrase() {
    NEW_KEYS_HAVE_ONE.store(true, Ordering::SeqCst);
}

/// This process asks no one for a passphrase (it serves, and has no one in front of it).
pub fn never_ask() {
    MAY_ASK.store(false, Ordering::SeqCst);
}

/// The terminal as the source of passphrases.
pub struct TerminalPassphrases;

/// What a process that may not ask says to whoever asked.
fn refusal(may_ask: bool) -> Result<(), String> {
    if may_ask {
        return Ok(());
    }
    Err("this node serves and has no one to ask for the passphrase: run agency root-sign on its terminal".to_owned())
}

/// The passphrase a person typed twice: not empty, and the same both times.
fn confirmed(first: Passphrase, again: Passphrase) -> Result<Passphrase, String> {
    if first.is_empty() {
        return Err(
            "an empty passphrase protects nothing: give one, or leave out --passphrase".to_owned(),
        );
    }
    if !first.is_same_as(&again) {
        return Err("the two passphrases differ; no key was made".to_owned());
    }
    Ok(first)
}

/// Types a line at the terminal with no echo. The reason holds nothing that was typed.
fn ask(prompt: &str) -> Result<Passphrase, String> {
    refusal(MAY_ASK.load(Ordering::SeqCst))?;
    rpassword::prompt_password(prompt)
        .map(Passphrase::new)
        .map_err(|_| "there is no terminal to ask for the passphrase at".to_owned())
}

impl Passphrases for TerminalPassphrases {
    fn for_new_key(&self, org: &Id) -> Result<Option<Passphrase>, String> {
        if !NEW_KEYS_HAVE_ONE.load(Ordering::SeqCst) {
            return Ok(None);
        }
        let first = ask(&format!("New passphrase for the root key of {org}: "))?;
        let again = ask("Again: ")?;
        confirmed(first, again).map(Some)
    }

    fn to_open(&self, org: &Id, attempt: u8) -> Result<Passphrase, String> {
        if attempt > 1 {
            eprintln!("That passphrase did not open the key.");
        }
        ask(&format!("Passphrase for the root key of {org}: "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_process_that_serves_asks_no_one_and_says_where_to_sign() {
        assert!(refusal(true).is_ok());
        let why = refusal(false).unwrap_err();
        assert!(why.contains("agency root-sign"), "{why}");
    }

    #[test]
    fn a_new_passphrase_is_kept_only_when_it_is_typed_twice_the_same_and_is_not_empty() {
        let words = |text: &str| Passphrase::new(text.to_owned());
        assert!(confirmed(words("same"), words("same")).is_ok());
        let why = |one: &str, two: &str| confirmed(words(one), words(two)).err();
        assert!(why("one", "two").unwrap().contains("differ"));
        assert!(confirmed(words("one"), words("One")).is_err());
        assert!(why("", "").unwrap().contains("empty"));
    }

    #[test]
    fn a_key_is_made_with_no_passphrase_unless_the_command_asked_for_one() {
        let org = Id::parse("acme").unwrap();
        assert!(!NEW_KEYS_HAVE_ONE.load(Ordering::SeqCst));
        assert!(
            TerminalPassphrases.for_new_key(&org).unwrap().is_none(),
            "and nobody is asked"
        );
    }
}
