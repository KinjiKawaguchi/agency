//! The one rule of which addresses are on the public internet, for every connection the node makes to an address
//! someone else named: a push service (`web_push`) and the `url` of a plugin built into the node (`checked_url`). Both
//! resolve a name through `public_addresses`, which refuses the name when any address it got is not public, and both
//! connect through a client from `direct`, which uses no proxy: a proxy would resolve the name again, past the check.
use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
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

/// Whether an address is one on the public internet: not this machine, not a private, shared, link-local,
/// documentation, multicast, or reserved range.
pub fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => is_public_v6(v6),
    }
}

fn is_public_v4(address: Ipv4Addr) -> bool {
    let [a, b, c, _] = address.octets();
    let is_shared = a == 100 && (64..128).contains(&b);
    let is_benchmark = a == 198 && (18..20).contains(&b);
    let is_protocol = a == 192 && b == 0 && c == 0;
    // `a == 0` holds the unspecified address, 0.0.0.0.
    !(address.is_loopback()
        || address.is_private()
        || address.is_link_local()
        || address.is_broadcast()
        || address.is_documentation()
        || address.is_multicast()
        || a == 0
        || a >= 240
        || is_shared
        || is_benchmark
        || is_protocol)
}

/// Only global unicast (`2000::/3`), without the documentation range, the 6to4 range that embeds an IPv4 address,
/// and the protocol assignments (`2001::/23`), which hold Teredo (`2001::/32`), another range that embeds one. An
/// IPv4-mapped address is not in `2000::/3`, so it is refused.
fn is_public_v6(address: Ipv6Addr) -> bool {
    let segments = address.segments();
    let is_global = segments[0] & 0xe000 == 0x2000;
    let is_documentation = segments[0] == 0x2001 && segments[1] == 0x0db8;
    let is_6to4 = segments[0] == 0x2002;
    let is_protocol_assignment = segments[0] == 0x2001 && segments[1] < 0x0200;
    is_global && !is_documentation && !is_6to4 && !is_protocol_assignment
}

#[cfg(test)]
mod tests;
