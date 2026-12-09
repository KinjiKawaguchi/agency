//! What the sign-in screen shows. One value says the state; where it comes from is a sign-in's error, the store's
//! error, or a read that found the sign-in gone. Nothing here carries a token, a code, a port the person did not
//! need, or the node's text: a state is told in the app's own words.
use desktop_client::{
    Error,
    signin::{SignInError, StoreError},
};
use desktop_words::Words;

/// How a sign-in that did not end with a token is told.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SignInFailure {
    /// No callback came in time.
    TimedOut,
    /// The node did not take the code (it does not say why).
    NotAccepted,
    /// The node limited the tries.
    Busy,
    Unreachable,
    /// The node's answer was not the protocol's, or it redirected the sign-in.
    BadAnswer,
    /// The system browser would not open.
    BrowserNotOpened,
}

/// The sign-in screen's states.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SignInScreen {
    /// Nothing kept yet, or the person cancelled: the invitation, with no error.
    Fresh,
    /// The browser has the node's page; this is the port to compare with it.
    Waiting {
        port: u16,
    },
    /// The kept sign-in is gone or is no longer accepted.
    Expired,
    /// The node does not sign the desktop app in.
    NotSetUp,
    /// There is no store to keep a sign-in in.
    NoSecretStore,
    /// A sign-in is kept, and the store would not give it back.
    StoreUnreadable,
    /// The app could not get ready to hear the browser's return.
    PortUnavailable,
    Failed(SignInFailure),
}

/// The one control a state offers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Control {
    SignIn,
    Cancel,
}

impl SignInScreen {
    pub fn control(self) -> Control {
        match self {
            Self::Waiting { .. } => Control::Cancel,
            _ => Control::SignIn,
        }
    }

    pub fn message(self, words: Words) -> String {
        match self {
            Self::Fresh => words.sign_in_fresh().into(),
            Self::Waiting { port } => words.sign_in_waiting(port),
            Self::Expired => words.sign_in_expired().into(),
            Self::NotSetUp => words.sign_in_not_set_up().into(),
            Self::NoSecretStore => words.sign_in_no_store().into(),
            Self::StoreUnreadable => words.sign_in_store_unreadable().into(),
            Self::PortUnavailable => words.sign_in_port().into(),
            Self::Failed(failure) => failure.message(words),
        }
    }

    pub fn control_label(self, words: Words) -> &'static str {
        match self.control() {
            Control::SignIn => words.sign_in_button(),
            Control::Cancel => words.sign_in_cancel(),
        }
    }

    /// A state a stable name is given, for a test or a capture to find.
    pub fn name(self) -> &'static str {
        match self {
            Self::Fresh => "signin-fresh",
            Self::Waiting { .. } => "signin-waiting",
            Self::Expired => "signin-expired",
            Self::NotSetUp => "signin-not-set-up",
            Self::NoSecretStore => "signin-no-store",
            Self::StoreUnreadable => "signin-store-unreadable",
            Self::PortUnavailable => "signin-port",
            Self::Failed(failure) => failure.name(),
        }
    }
}

impl SignInFailure {
    pub fn message(self, words: Words) -> String {
        match self {
            Self::TimedOut => words.sign_in_timed_out().into(),
            Self::NotAccepted => words.sign_in_not_accepted_text(),
            Self::Busy => words.sign_in_busy().into(),
            Self::Unreachable => words.sign_in_unreachable().into(),
            Self::BadAnswer => words.sign_in_bad_answer().into(),
            Self::BrowserNotOpened => words.sign_in_browser().into(),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::TimedOut => "signin-timed-out",
            Self::NotAccepted => "signin-not-accepted",
            Self::Busy => "signin-busy",
            Self::Unreachable => "signin-unreachable",
            Self::BadAnswer => "signin-bad-answer",
            Self::BrowserNotOpened => "signin-browser",
        }
    }
}

impl From<SignInError> for SignInScreen {
    fn from(error: SignInError) -> Self {
        match error {
            SignInError::NotSetUp => Self::NotSetUp,
            SignInError::NoSecretStore => Self::NoSecretStore,
            SignInError::Random | SignInError::Listener => Self::PortUnavailable,
            SignInError::Cancelled => Self::Fresh,
            SignInError::TimedOut => Self::Failed(SignInFailure::TimedOut),
            SignInError::Refused => Self::Failed(SignInFailure::NotAccepted),
            SignInError::TooManyTries => Self::Failed(SignInFailure::Busy),
            SignInError::Unreachable => Self::Failed(SignInFailure::Unreachable),
            SignInError::Redirected | SignInError::BadAnswer => {
                Self::Failed(SignInFailure::BadAnswer)
            }
            SignInError::Browser => Self::Failed(SignInFailure::BrowserNotOpened),
        }
    }
}

impl From<StoreError> for SignInScreen {
    /// A store asked for a kept sign-in: none to ask is the first of the two, a failed read the second.
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::Unavailable => Self::NoSecretStore,
            StoreError::Failed => Self::StoreUnreadable,
        }
    }
}

impl SignInScreen {
    /// A read with a kept sign-in found it no longer works: the node redirected it to a sign-in, did not take it (401),
    /// or answered for another account. `None` is any other read failure, which the inbox tells itself. A refusal of
    /// the account (403) is one of those: a new sign-in does not mend it.
    pub fn from_read(error: Error) -> Option<Self> {
        matches!(
            error,
            Error::Redirect | Error::SignInNotTaken | Error::WrongAccount
        )
        .then_some(Self::Expired)
    }
}
