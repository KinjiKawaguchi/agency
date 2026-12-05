//! A home node's origin: where its Client API is read, and the only place a sign-in's token goes.
use crate::{Error, Result};
use url::{Host, Url};

/// `https://<host>[:port]`, or `http` on a loopback host for a disposable local node; no user, path, query or
/// fragment, and no space anywhere in the text.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct NodeOrigin(Url);

impl NodeOrigin {
    pub fn new(input: &str) -> Result<Self> {
        let url = Url::parse(input).map_err(|_| Error::InvalidAddress)?;
        let is_loopback = is_loopback(&url);
        if !(url.scheme() == "https" || url.scheme() == "http" && is_loopback)
            || url.host().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.path() != "/"
            || url.query().is_some()
            || url.fragment().is_some()
            || input.chars().any(char::is_whitespace)
        {
            return Err(Error::InvalidAddress);
        }
        Ok(Self(url))
    }

    pub fn url(&self) -> &Url {
        &self.0
    }

    /// `scheme://host[:port]`, without a trailing slash.
    pub fn text(&self) -> String {
        self.0.origin().ascii_serialization()
    }

    pub fn is_loopback(&self) -> bool {
        is_loopback(&self.0)
    }
}

fn is_loopback(url: &Url) -> bool {
    match url.host() {
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        Some(Host::Domain(name)) => name == "localhost",
        None => false,
    }
}
