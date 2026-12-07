//! The token store over the platform's own credential store: the Windows credential manager, or the Linux Secret
//! Service. The platform is behind `Credentials`, so this part holds everything that decides what is kept and what
//! is refused, and runs on any system. A sandboxed Linux process, where the platform's library would fall back to
//! a file of its own, has no store: a token is never in a file.
use super::{StoreError, TokenKey, TokenStore};
use crate::Token;
use std::path::Path;

/// The name the check asks for. No token is ever kept under it.
const CHECK_NAME: &str = "agency-desktop-store-check";

/// A platform's answer that is not an answer. It carries nothing: a platform's own error text could hold a secret.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CredentialsError;

/// The platform's credential store, by name: a name (the platform calls it a URL), the user name stored with it,
/// and a secret.
pub trait Credentials: Send + Sync {
    fn read(&self, name: &str) -> Result<Option<(String, Vec<u8>)>, CredentialsError>;
    fn write(&self, name: &str, user: &str, secret: &[u8]) -> Result<(), CredentialsError>;
    fn delete(&self, name: &str) -> Result<(), CredentialsError>;
}

pub struct CredentialStore<C> {
    credentials: C,
    is_sandboxed: bool,
}

impl<C: Credentials> CredentialStore<C> {
    /// A store over the platform's, which is none when this process is sandboxed (Flatpak or Snap).
    pub fn new(credentials: C) -> Self {
        Self::with_sandbox(credentials, is_sandboxed())
    }

    pub fn with_sandbox(credentials: C, is_sandboxed: bool) -> Self {
        Self {
            credentials,
            is_sandboxed,
        }
    }

    fn usable(&self) -> Result<&C, StoreError> {
        if self.is_sandboxed {
            return Err(StoreError::Unavailable);
        }
        Ok(&self.credentials)
    }
}

/// The name a key is kept under: the node and the account, so the same account on another node, or another
/// account on this node, is another entry.
fn name_of(key: &TokenKey) -> String {
    format!("agency-desktop-token:{}#{}", key.origin(), key.account())
}

impl<C: Credentials> TokenStore for CredentialStore<C> {
    /// Asks the platform for a name nothing is kept under. A store that is not there, or is locked and not
    /// opened, answers with an error; nothing is written.
    fn check(&self) -> Result<(), StoreError> {
        self.usable()?
            .read(CHECK_NAME)
            .map(|_| ())
            .map_err(|_| StoreError::Unavailable)
    }

    fn load(&self, key: &TokenKey) -> Result<Option<Token>, StoreError> {
        let kept = self
            .usable()?
            .read(&name_of(key))
            .map_err(|_| StoreError::Failed)?;
        let Some((user, secret)) = kept else {
            return Ok(None);
        };
        // An entry under this name that is not this account's is not ours to hand out.
        if user != key.account() {
            return Err(StoreError::Failed);
        }
        let text = String::from_utf8(secret).map_err(|_| StoreError::Failed)?;
        Token::new(&text).map(Some).map_err(|_| StoreError::Failed)
    }

    fn save(&self, key: &TokenKey, token: &Token) -> Result<(), StoreError> {
        self.usable()?
            .write(&name_of(key), key.account(), token.expose().as_bytes())
            .map_err(|_| StoreError::Failed)
    }

    fn discard(&self, key: &TokenKey) -> Result<(), StoreError> {
        self.usable()?
            .delete(&name_of(key))
            .map_err(|_| StoreError::Failed)
    }
}

/// Whether this process runs in a Flatpak or Snap sandbox, where the platform's library keeps its secrets in a file
/// of the application's own.
fn is_sandboxed() -> bool {
    cfg!(target_os = "linux")
        && (Path::new("/.flatpak-info").exists()
            || std::env::var_os("FLATPAK_ID").is_some()
            || std::env::var_os("SNAP").is_some())
}
