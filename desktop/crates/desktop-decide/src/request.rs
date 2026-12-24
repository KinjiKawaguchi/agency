//! What the person decides on, what they wrote, and how they asked to send it.
use agency_proto::view::AnswerWith;
use agency_proto::{Id, PublicKey};

/// One request's explanation as one value: equal when it is the same explanation, so that a rewritten one is told
/// from the one the person read. The app makes it from the explanation's canonical JSON, as the web does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExplanationKey(String);

impl ExplanationKey {
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }
}

/// An open request as the app last read it: where its answer goes, the keys of its options, and its explanation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decidable {
    pub org: Id,
    pub team: Id,
    pub answer_with: AnswerWith,
    pub option_keys: Vec<String>,
    pub explanation: ExplanationKey,
}

/// What the person wrote in the box: the option they picked, if any, and their words.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    pub choice: Option<String>,
    pub text: String,
}

impl Draft {
    /// The draft after the option with `option_key` is pressed: that option is picked, or none is when it was the one
    /// picked. The words written stay.
    pub fn after_press(&self, option_key: &str) -> Self {
        let choice = (self.choice.as_deref() != Some(option_key)).then(|| option_key.to_owned());
        Self {
            choice,
            ..self.clone()
        }
    }

    /// These words with what was written since behind them, and the option picked since where there is one, as a
    /// refused comment comes back on the web.
    pub fn followed_by(&self, since: &Self) -> Self {
        let has_new_words = !since.text.trim().is_empty();
        let text = match (has_new_words, self.text.trim().is_empty()) {
            (false, _) => self.text.clone(),
            (true, true) => since.text.clone(),
            (true, false) => format!("{}\n\n{}", self.text, since.text),
        };
        Self {
            choice: since.choice.clone().or_else(|| self.choice.clone()),
            text,
        }
    }
}

/// Which of the box's buttons the person pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendKind {
    /// Decide, with the option picked (or answer, on a request without options).
    Decide,
    /// Send words back without deciding: never carries an option, whatever the box has picked.
    Comment,
}

/// The person's setting for the confirmation before a send: it is asked every time until they choose not to be
/// asked. A changed explanation that they have read asks it once more whatever this says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confirmation {
    Ask,
    Skip,
}

/// The app's device on this home node and account: the account it decides for, and its kept public identity. Only
/// the public key is here; the private key stays in the platform's provider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signer {
    pub account: Id,
    pub device: Id,
    pub key: PublicKey,
}
