//! Where a sign-in's token is kept between runs: the operating system's secret store, behind this port. A token
//! belongs to one home node and one account. There is no other place for it: without a store there is no sign-in,
//! and never a file in its place.
use crate::{Error, NodeOrigin, Result, Token};

/// The home node and the account a token was handed over for.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct TokenKey {
    origin: String,
    account: String,
}

impl TokenKey {
    /// An account is the node's own identifier: 1 to 128 visible ASCII characters.
    pub fn new(origin: &NodeOrigin, account: &str) -> Result<Self> {
        let is_account = (1..=128).contains(&account.len())
            && account.bytes().all(|byte| byte.is_ascii_graphic());
        if !is_account {
            return Err(Error::InvalidIdentity);
        }
        Ok(Self {
            origin: origin.text(),
            account: account.to_owned(),
        })
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }

    pub fn account(&self) -> &str {
        &self.account
    }
}

/// Why a store gave no answer. Neither carries a token or a key.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoreError {
    /// There is no secret store on this computer, or it is locked.
    Unavailable,
    /// The store could not do this one thing.
    Failed,
}

pub trait TokenStore: Send + Sync {
    /// The account whose token was last kept for this node, so a later start knows which key to ask for.
    fn account_of(&self, origin: &NodeOrigin) -> std::result::Result<Option<String>, StoreError>;
    /// Whether the store can be used at all, asked before a sign-in starts.
    fn check(&self) -> std::result::Result<(), StoreError>;
    fn load(&self, key: &TokenKey) -> std::result::Result<Option<Token>, StoreError>;
    fn save(&self, key: &TokenKey, token: &Token) -> std::result::Result<(), StoreError>;
    fn discard(&self, key: &TokenKey) -> std::result::Result<(), StoreError>;
}
