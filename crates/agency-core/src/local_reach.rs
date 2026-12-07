//! Whether a node can be reached from this machine only: it listens on a loopback address and says its own origin is
//! one. A phone, another machine, or another node cannot reach it, however it is added to the org.
use std::net::IpAddr;

/// Whether the address a node listens on (`host:port`) and the origin it gives itself (`http://host:port`) are both
/// loopback. A node that listens on loopback but gives a public origin is behind a proxy or a tunnel, which others reach.
pub fn is_reached_on_this_machine_only(listen: &str, url: &str) -> bool {
    is_loopback(host_of(listen)) && is_loopback(host_of(url))
}

/// The host of an address or an origin: no scheme, user, port, path, or brackets.
fn host_of(text: &str) -> &str {
    let rest = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"))
        .unwrap_or(text);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    if let Some(bracketed) = authority.strip_prefix('[') {
        return bracketed.split(']').next().unwrap_or(bracketed);
    }
    authority.split(':').next().unwrap_or(authority)
}

fn is_loopback(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host == "localhost" || host.ends_with(".localhost") {
        return true;
    }
    host.parse::<IpAddr>()
        .is_ok_and(|address| address.is_loopback())
}

#[cfg(test)]
mod tests;
