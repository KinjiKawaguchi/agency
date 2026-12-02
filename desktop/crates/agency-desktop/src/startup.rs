//! Startup discovery does not read an account or establish admission.
use desktop_client::{ClientIdentity, Compatibility, ReadClient, ReadTransport, Result};
use desktop_words::Words;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    Checking,
    Compatible,
    Unreported,
    UpdateApp,
    UpdateNode,
    Failed,
}

impl Phase {
    pub fn from_result(result: Result<Option<Compatibility>>) -> Self {
        match result {
            Ok(Some(Compatibility::Compatible)) => Self::Compatible,
            Ok(Some(Compatibility::UpdateApp)) => Self::UpdateApp,
            Ok(Some(Compatibility::UpdateNode)) => Self::UpdateNode,
            Ok(None) => Self::Unreported,
            Err(_) => Self::Failed,
        }
    }

    pub fn message(self, words: Words) -> &'static str {
        match self {
            Self::Checking => words.startup_checking(),
            Self::Compatible => words.startup_compatible(),
            Self::Unreported => words.startup_unreported(),
            Self::UpdateApp => words.update_app(),
            Self::UpdateNode => words.update_node(),
            Self::Failed => words.startup_failed(),
        }
    }

    pub fn selector(self) -> &'static str {
        match self {
            Self::Checking => "startup-checking",
            Self::Compatible => "startup-compatible",
            Self::Unreported => "startup-unreported",
            Self::UpdateApp => "startup-update-app",
            Self::UpdateNode => "startup-update-node",
            Self::Failed => "startup-failed",
        }
    }
}

/// A signed-in transport can use the same check. The identity is the executable's, not a library version.
pub fn discover(transport: impl ReadTransport) -> Result<Option<Compatibility>> {
    let identity = ClientIdentity::current(env!("CARGO_PKG_VERSION"), None)?;
    let client = ReadClient::new(transport, identity.clone());
    Ok(client.about()?.map(|about| about.check(&identity)))
}

#[cfg(test)]
#[path = "startup_tests.rs"]
mod tests;
