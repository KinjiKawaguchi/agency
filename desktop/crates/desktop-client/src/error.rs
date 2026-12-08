use std::fmt;

/// Failures contain no response body, credentials, node address or request text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidAddress,
    InvalidIdentity,
    InvalidPath,
    /// A write the app was asked to make that the node would not take as written (a read mark of an entry that cannot be one).
    InvalidRequest,
    InvalidResponse,
    ResponseTooLarge,
    /// The node refused the account (403): what it asked is not the account's.
    NotAdmitted,
    /// The node did not take the sign-in the read carried (401): it ended or was made with a key the node does not
    /// know, which a new sign-in mends. It is not a refusal of the account.
    SignInNotTaken,
    Redirect,
    Transport,
    Rejected(u16),
    /// A read answered for an account other than the one its token was kept for.
    WrongAccount,
    UpdateApp,
    UpdateNode,
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidAddress => "The node address is not valid.",
            Self::InvalidIdentity => "The app release identity is not valid.",
            Self::InvalidPath => "The node identifier is not valid.",
            Self::InvalidRequest => "The request is not valid.",
            Self::InvalidResponse => "The node answer could not be read.",
            Self::ResponseTooLarge => "The node answer is too large.",
            Self::NotAdmitted => "The node did not admit the app.",
            Self::SignInNotTaken => "The node did not take the sign-in.",
            Self::Redirect => "The node redirected a Client API read.",
            Self::Transport => "The node could not be reached.",
            Self::Rejected(_) => "The node refused the read.",
            Self::WrongAccount => "The node answered for another account.",
            Self::UpdateApp => "The app needs to be updated.",
            Self::UpdateNode => "The home node needs to be updated.",
        };
        out.write_str(message)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;
