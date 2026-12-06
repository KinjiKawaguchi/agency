//! The `url` a plugin built into the node connects to ("Plugins" in docs/protocol.md): the node resolves the name once,
//! refuses it when any address it got is not public (`public_address`, the rule web push keeps too), and connects to
//! the addresses it checked, never to a second resolution of the name, since a name that answers differently the second
//! time is the way round the check. It follows no redirect, sends no body and no header of its own, and reads the
//! status and the time, never the body.
//!
//! A `CheckedUrl` is for one connection: each connection checks again. A plugin built into the node connects to a
//! `url` only through this module (none is built in yet). A command plugin makes its own connections, and the node
//! checks only the shape of its `url` setting (`agency_proto::plugin::check_setting`).
use crate::public_address::is_public;
use reqwest::Url;
use std::future::Future;
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Resolves a name and a port to addresses: the system's resolver (`system_lookup`), or a stand-in in a test.
pub type Lookup = Arc<
    dyn Fn(String, u16) -> Pin<Box<dyn Future<Output = std::io::Result<Vec<SocketAddr>>> + Send>>
        + Send
        + Sync,
>;

/// The system's resolver.
pub fn system_lookup() -> Lookup {
    Arc::new(|host, port| {
        Box::pin(async move {
            Ok(tokio::net::lookup_host((host.as_str(), port))
                .await?
                .collect())
        })
    })
}

/// Why a `url` is not connected to. The words name no address and no part of the url.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UrlRefused {
    /// Not an `https` url with a host and no user information.
    NotHttps,
    /// The name resolved to no address, or could not be resolved.
    NotResolved,
    /// An address the name resolved to, or the address the url names, is not on the public internet.
    NotPublic,
}

impl UrlRefused {
    pub fn words(self) -> &'static str {
        match self {
            Self::NotHttps => "the url is not https with a host and no user information",
            Self::NotResolved => "the url's host does not resolve",
            Self::NotPublic => "the url's host has an address that is not on the public internet",
        }
    }
}

/// A url whose host was resolved once, every address of which is public: what one connection may reach.
#[derive(Debug)]
pub struct CheckedUrl {
    url: Url,
    host: String,
    addresses: Vec<SocketAddr>,
}

/// Resolves the host of `url` once with `lookup` and checks every address it got; an address the url names itself is
/// checked without a lookup.
pub async fn check(url: &str, lookup: &Lookup) -> Result<CheckedUrl, UrlRefused> {
    let url = Url::parse(url).map_err(|_| UrlRefused::NotHttps)?;
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return Err(UrlRefused::NotHttps);
    }
    let port = url.port_or_known_default().unwrap_or(443);
    let host = url.host_str().ok_or(UrlRefused::NotHttps)?.to_owned();
    // An address the url names itself is written in brackets when it is IPv6.
    let literal = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<IpAddr>();
    let addresses = match literal {
        Ok(address) => vec![SocketAddr::new(address, port)],
        Err(_) => lookup(host.clone(), port)
            .await
            .map_err(|_| UrlRefused::NotResolved)?,
    };
    if addresses.is_empty() {
        return Err(UrlRefused::NotResolved);
    }
    if addresses.iter().any(|address| !is_public(address.ip())) {
        return Err(UrlRefused::NotPublic);
    }
    Ok(CheckedUrl {
        url,
        host,
        addresses,
    })
}

/// What one connection read: the status, and how long the answer took to come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reached {
    pub status: u16,
    pub took: Duration,
}

/// Why a connection read no status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unreached {
    TimedOut,
    Failed,
}

impl CheckedUrl {
    /// Connects to one of the checked addresses (the name is not resolved again) with a `GET` that has no body, follows
    /// no redirect, uses no proxy (a proxy would resolve the name again), and reads the status within `within`; the
    /// body is never read.
    pub async fn reach(&self, within: Duration) -> Result<Reached, Unreached> {
        self.reach_with(reqwest::Client::builder(), within).await
    }

    /// `reach`, from `builder`: a test hands it one that already names a proxy, to show that none is used.
    async fn reach_with(
        &self,
        builder: reqwest::ClientBuilder,
        within: Duration,
    ) -> Result<Reached, Unreached> {
        let client = builder
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .resolve_to_addrs(&self.host, &self.addresses)
            .timeout(within)
            .build()
            .map_err(|_| Unreached::Failed)?;
        let started = Instant::now();
        let response = client.get(self.url.clone()).send().await.map_err(|error| {
            if error.is_timeout() {
                Unreached::TimedOut
            } else {
                Unreached::Failed
            }
        })?;
        let reached = Reached {
            status: response.status().as_u16(),
            took: started.elapsed(),
        };
        drop(response);
        Ok(reached)
    }

    /// A url that skips the check, pinned to `addresses`, for a test of the connection against a local listener.
    #[cfg(test)]
    fn pinned(url: &str, addresses: Vec<SocketAddr>) -> Self {
        let url = Url::parse(url).unwrap();
        let host = url.host_str().unwrap().to_owned();
        Self {
            url,
            host,
            addresses,
        }
    }
}

#[cfg(test)]
mod tests;
