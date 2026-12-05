//! Signing the desktop app in to its home node through the system browser and a loopback callback (protocol,
//! "App sign-in", `via=loopback`, RFC 8252). This part holds the values the app keeps to itself and the listener
//! the browser comes back to; redeeming the code and keeping the token are separate.
mod loopback;
mod secret;

pub use loopback::{Code, Loopback, SignInError};
pub use secret::{Secret, challenge_of};

use url::Url;

/// What one sign-in keeps: the state it expects back and the verifier only it knows.
pub struct SignInStart {
    pub state: Secret,
    pub verifier: Secret,
}

impl SignInStart {
    pub fn new() -> Result<Self, SignInError> {
        Ok(Self {
            state: Secret::random()?,
            verifier: Secret::random()?,
        })
    }

    /// The challenge the handoff carries for this sign-in's verifier.
    pub fn challenge(&self) -> String {
        challenge_of(self.verifier.text())
    }

    /// The node's handoff for this sign-in: exactly `state`, `challenge`, `via=loopback` and `port`, in that order.
    /// The verifier is never in it.
    pub fn handoff(&self, origin: &Url, port: u16) -> Url {
        let mut url = origin.clone();
        url.set_path("/app/handoff");
        url.set_query(Some(&format!(
            "state={}&challenge={}&via=loopback&port={port}",
            self.state.text(),
            self.challenge()
        )));
        url.set_fragment(None);
        url
    }
}
