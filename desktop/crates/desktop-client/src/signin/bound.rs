//! Reads with a kept token, for the one account it was kept for. When a read of `/api/me` answers for another
//! account, the token is discarded: it must not go on reading for someone it was not handed over to.
use super::{StoreError, TokenKey, TokenStore};
use crate::{
    ClientIdentity, Error, NodeOrigin, ReadResponse, ReadRoute, ReadTransport, Result,
    SignedInTransport, WriteResponse, WriteRoute, WriteTransport,
};
use serde_json::Value;
use std::sync::Arc;

/// A transport that holds the token of one home node and account, and says which: the pair is what the token was kept
/// for, never a value a caller gives.
pub trait KeptFor {
    fn kept_for(&self) -> &TokenKey;
}

pub struct StoredTransport {
    inner: SignedInTransport,
    store: Arc<dyn TokenStore>,
    key: TokenKey,
}

impl StoredTransport {
    /// The transport of a kept token. `Ok(None)` is no token kept: the app is signed out. A store that cannot be
    /// read gives its own error, and no read happens without a token.
    pub fn open(
        origin: &NodeOrigin,
        store: Arc<dyn TokenStore>,
        key: TokenKey,
    ) -> std::result::Result<Option<Self>, StoreError> {
        // A token goes only to the origin it was handed over for.
        if key.origin() != origin.text() {
            return Ok(None);
        }
        let Some(token) = store.load(&key)? else {
            return Ok(None);
        };
        let inner =
            SignedInTransport::new(origin.clone(), token).map_err(|_| StoreError::Failed)?;
        Ok(Some(Self { inner, store, key }))
    }

    fn answers_for(&self, body: &[u8]) -> bool {
        let value: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
        value.pointer("/account/id").and_then(Value::as_str) == Some(self.key.account())
    }
}

impl KeptFor for StoredTransport {
    fn kept_for(&self) -> &TokenKey {
        &self.key
    }
}

impl ReadTransport for StoredTransport {
    fn get(&self, route: &ReadRoute, identity: &ClientIdentity) -> Result<ReadResponse> {
        let response = self.inner.get(route, identity)?;
        if *route == ReadRoute::Me && response.status == 200 && !self.answers_for(&response.body) {
            // Whether or not the store can forget it, no answer for the other account is handed on.
            let _ = self.store.discard(&self.key);
            return Err(Error::WrongAccount);
        }
        Ok(response)
    }
}

impl WriteTransport for StoredTransport {
    fn post(
        &self,
        route: &WriteRoute,
        body: &[u8],
        identity: &ClientIdentity,
    ) -> Result<WriteResponse> {
        self.inner.post(route, body, identity)
    }
}
