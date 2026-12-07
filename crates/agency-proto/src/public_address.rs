//! Which addresses are on the public internet, and which origins name one that is not. One rule for the node's own
//! connections (`agency-adapters::public_address`) and for the versions of an org's definition that place a team
//! (`agency-core`), so that what a node refuses to connect to it does not accept as a team's place either.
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

/// Whether an origin (`http://host[:port]` or `https://host[:port]`) names a place that is not on the public internet
/// by what it spells: `localhost` or a name under it, an IP literal that `is_public` refuses (`127.0.0.1`, `[::1]`,
/// `10.0.0.5`, `0.0.0.0`, `169.254.169.254`), or a host that a URL parser reads as an IPv4 address written another way
/// (`2130706433`, `0x7f.1`, `127.1`): a name's last label is never a number. A name that resolves to such an address
/// is not seen here; the connection refuses it after resolving (`agency-adapters::public_address`).
pub fn names_a_local_place(origin: &str) -> bool {
    let rest = origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://"))
        .unwrap_or(origin);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    if let Some(bracketed) = authority.strip_prefix('[') {
        let literal = bracketed.split(']').next().unwrap_or(bracketed);
        return literal
            .parse::<Ipv6Addr>()
            .map_or(true, |a| !is_public(IpAddr::V6(a)));
    }
    let host = authority
        .split(':')
        .next()
        .unwrap_or(authority)
        .trim_end_matches('.');
    let host = host.to_ascii_lowercase();
    if host == "localhost" || host.ends_with(".localhost") {
        return true;
    }
    if let Ok(address) = host.parse::<Ipv4Addr>() {
        return !is_public(IpAddr::V4(address));
    }
    let last = host.rsplit('.').next().unwrap_or(&host);
    let is_number = !last.is_empty()
        && (last.bytes().all(|b| b.is_ascii_digit())
            || last
                .strip_prefix("0x")
                .is_some_and(|hex| hex.bytes().all(|b| b.is_ascii_hexdigit())));
    is_number
}

#[cfg(test)]
mod tests;
