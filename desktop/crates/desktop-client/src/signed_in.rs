//! Client API reads for a signed-in app: the token the home node handed over (protocol, "App sign-in") goes in
//! `cf-access-token`, to that node's origin only. A redirect is never followed: behind Access it means the token is
//! no longer accepted, which the app reads as signed out.
use crate::{
    ClientIdentity, Error, NodeOrigin, Result,
    transport::{
        ReadResponse, ReadRoute, ReadTransport, WriteResponse, WriteRoute, WriteTransport, read,
        write,
    },
};
use reqwest::{blocking::Client, header::HeaderValue, redirect::Policy};
use std::{fmt, time::Duration};

pub const TOKEN_HEADER: &str = "cf-access-token";
/// The longest token kept: a signed Access assertion is a few kilobytes.
pub const MAX_TOKEN_BYTES: usize = 16 * 1024;

/// The sign-in the home node handed over. It is never shown, and leaves the app only in `cf-access-token`.
#[derive(Clone)]
pub struct Token(HeaderValue);

impl Token {
    /// Takes the node's token: 1 to `MAX_TOKEN_BYTES` visible ASCII characters, with no space.
    pub fn new(text: &str) -> Result<Self> {
        let is_token = (1..=MAX_TOKEN_BYTES).contains(&text.len())
            && text.bytes().all(|byte| byte.is_ascii_graphic());
        if !is_token {
            return Err(Error::InvalidResponse);
        }
        let mut value = HeaderValue::from_str(text).map_err(|_| Error::InvalidResponse)?;
        // Kept out of the HTTP stack's own logs and debug output.
        value.set_sensitive(true);
        Ok(Self(value))
    }
}

impl Token {
    /// The token's text, for a store that keeps it between runs. It is a secret: it goes nowhere else.
    pub fn expose(&self) -> &str {
        self.0.to_str().unwrap_or_default()
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("Token(…)")
    }
}

/// Reads one home node with its token. The origin is fixed when it is made, so a changed node address needs a new
/// transport with that node's own token.
pub struct SignedInTransport {
    origin: NodeOrigin,
    token: Token,
    client: Client,
    timeout: Duration,
}

impl SignedInTransport {
    pub fn new(origin: NodeOrigin, token: Token) -> Result<Self> {
        let timeout = Duration::from_secs(10);
        let builder = Client::builder()
            .redirect(Policy::none())
            .timeout(timeout)
            .connect_timeout(timeout);
        // A proxy set for the system is used for a remote node; a local node is reached directly.
        let builder = if origin.is_loopback() {
            builder.no_proxy()
        } else {
            builder
        };
        let client = builder.build().map_err(|_| Error::Transport)?;
        Ok(Self {
            origin,
            token,
            client,
            timeout,
        })
    }
}

impl fmt::Debug for SignedInTransport {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("SignedInTransport")
            .field("origin", &self.origin.text())
            .field("token", &self.token)
            .finish()
    }
}

impl ReadTransport for SignedInTransport {
    fn get(&self, route: &ReadRoute, identity: &ClientIdentity) -> Result<ReadResponse> {
        let url = self
            .origin
            .url()
            .join(&route.path()?)
            .map_err(|_| Error::InvalidPath)?;
        let request = self
            .client
            .get(url)
            .header(TOKEN_HEADER, self.token.0.clone());
        read(request, self.timeout, identity)
    }
}

impl WriteTransport for SignedInTransport {
    fn post(
        &self,
        route: &WriteRoute,
        body: &[u8],
        identity: &ClientIdentity,
    ) -> Result<WriteResponse> {
        let url = self
            .origin
            .url()
            .join(&route.path()?)
            .map_err(|_| Error::InvalidPath)?;
        let request = self
            .client
            .post(url)
            .header(TOKEN_HEADER, self.token.0.clone());
        write(request, body, self.timeout, identity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_token_header_is_marked_sensitive() {
        assert!(Token::new("abc").unwrap().0.is_sensitive());
    }
}
