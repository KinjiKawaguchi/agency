//! The addresses a grant accepts calls from (docs/protocol.md, "Agent keys"): a grant that names none is used from
//! anywhere; one that names some takes a call only when its caller's address is one of them or inside one of their
//! networks. An entry is an IPv4 or IPv6 address, or a network written as `<address>/<prefix length>`.
use crate::error::{Error, Result};
use std::net::IpAddr;

/// The most addresses and networks one grant names.
pub const MAX_CALLERS: usize = 16;

/// An address, or the network of the first `prefix` bits of `address`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallerRange {
    address: IpAddr,
    prefix: u8,
}

impl CallerRange {
    /// `<address>` or `<address>/<prefix length>`. An IPv4 address written inside IPv6 (`::ffff:192.0.2.1`) is that
    /// IPv4 address. The bits past the prefix are cleared, so `192.0.2.7/24` is `192.0.2.0/24`.
    pub fn parse(text: &str) -> Result<Self> {
        let refused = |why: &str| {
            Error::bad_request(format!(
                "'{text}' is not an address the grant can accept calls from: {why} (write an address such as 203.0.113.7, or a network such as 203.0.113.0/24 or 2001:db8::/48)"
            ))
        };
        let (address, prefix) = match text.split_once('/') {
            Some((address, prefix)) => (address, Some(prefix)),
            None => (text, None),
        };
        let address = address
            .parse::<IpAddr>()
            .map_err(|_| refused("not an IPv4 or IPv6 address"))?
            .to_canonical();
        let most = bits(address);
        let prefix = match prefix {
            None => most,
            Some(prefix) if prefix.is_empty() || !prefix.bytes().all(|b| b.is_ascii_digit()) => {
                return Err(refused("the prefix length is not a number"));
            }
            Some(prefix) => prefix
                .parse::<u8>()
                .ok()
                .filter(|prefix| (1..=most).contains(prefix))
                .ok_or_else(|| refused(&format!("the prefix length is not 1 to {most}")))?,
        };
        Ok(Self {
            address: masked(address, prefix),
            prefix,
        })
    }

    /// Whether `caller` is this address, or inside this network. An address of the other family never is.
    pub fn contains(&self, caller: IpAddr) -> bool {
        let caller = caller.to_canonical();
        bits(caller) == bits(self.address) && masked(caller, self.prefix) == self.address
    }
}

impl std::fmt::Display for CallerRange {
    /// An address alone when the prefix is the whole address, else the network.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.prefix == bits(self.address) {
            true => write!(f, "{}", self.address),
            false => write!(f, "{}/{}", self.address, self.prefix),
        }
    }
}

fn bits(address: IpAddr) -> u8 {
    match address {
        IpAddr::V4(_) => 32,
        IpAddr::V6(_) => 128,
    }
}

/// The address with every bit past the first `prefix` cleared.
fn masked(address: IpAddr, prefix: u8) -> IpAddr {
    match address {
        IpAddr::V4(v4) => {
            let mask = u32::MAX.checked_shl(32 - u32::from(prefix)).unwrap_or(0);
            IpAddr::V4((u32::from(v4) & mask).into())
        }
        IpAddr::V6(v6) => {
            let mask = u128::MAX.checked_shl(128 - u32::from(prefix)).unwrap_or(0);
            IpAddr::V6((u128::from(v6) & mask).into())
        }
    }
}

/// The entries the owner gave, each written as `CallerRange` writes it, in their order, without repeats: refused for
/// one that does not parse and for more than `MAX_CALLERS`.
pub fn normalized(entries: &[String]) -> Result<Vec<String>> {
    let mut kept: Vec<String> = Vec::new();
    for entry in entries {
        let written = CallerRange::parse(entry.trim())?.to_string();
        if !kept.contains(&written) {
            kept.push(written);
        }
    }
    if kept.len() > MAX_CALLERS {
        return Err(Error::bad_request(format!(
            "a grant accepts calls from at most {MAX_CALLERS} addresses or networks"
        )));
    }
    Ok(kept)
}

/// Whether a grant that names `callers` takes a call from `caller`: any caller when it names none; otherwise only a
/// caller whose address is known and is one of them or inside one of them. An entry that does not parse accepts no one.
pub fn accepts(callers: &[String], caller: Option<&str>) -> bool {
    if callers.is_empty() {
        return true;
    }
    let Some(caller) = caller.and_then(|caller| caller.parse::<IpAddr>().ok()) else {
        return false;
    };
    callers.iter().any(|entry| {
        CallerRange::parse(entry)
            .ok()
            .is_some_and(|range| range.contains(caller))
    })
}

#[cfg(test)]
mod tests;
