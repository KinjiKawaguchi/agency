//! The one rule of which addresses are on the public internet, for every connection the node makes to an address
//! someone else named: a push service (`web_push`) and the `url` of a plugin built into the node (`checked_url`).
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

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

/// Only global unicast (`2000::/3`), without the documentation range and the 6to4 range that embeds an
/// IPv4 address. An IPv4-mapped address is not in `2000::/3`, so it is refused.
fn is_public_v6(address: Ipv6Addr) -> bool {
    let segments = address.segments();
    let is_global = segments[0] & 0xe000 == 0x2000;
    let is_documentation = segments[0] == 0x2001 && segments[1] == 0x0db8;
    let is_6to4 = segments[0] == 0x2002;
    is_global && !is_documentation && !is_6to4
}

#[cfg(test)]
mod tests;
