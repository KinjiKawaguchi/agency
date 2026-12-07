//! The one rule of which addresses are on the public internet, for every connection the node makes to an address
//! someone else named: a push service (`web_push`) and the `url` of a plugin built into the node (`checked_url`). Both
//! resolve a name through `public_addresses`, which refuses the name when any address it got is not public, and both
//! connect through a client from `direct`, which uses no proxy: a proxy would resolve the name again, past the check.
use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;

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

/// Why a name's addresses are not connected to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressRefused {
    /// The name resolved to no address, or could not be resolved.
    NotResolved,
    /// An address the name resolved to is not on the public internet.
    NotPublic,
}

/// The addresses `host` resolves to with `lookup`, when there is one and every one is public.
pub async fn public_addresses(
    lookup: &Lookup,
    host: String,
    port: u16,
) -> Result<Vec<SocketAddr>, AddressRefused> {
    let addresses = lookup(host, port)
        .await
        .map_err(|_| AddressRefused::NotResolved)?;
    if addresses.is_empty() {
        return Err(AddressRefused::NotResolved);
    }
    if addresses.iter().any(|address| !is_public(address.ip())) {
        return Err(AddressRefused::NotPublic);
    }
    Ok(addresses)
}

/// `builder`, made to follow no redirect and to use no proxy, the environment's included.
pub fn direct(builder: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    builder
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
}

pub use agency_proto::public_address::is_public;
