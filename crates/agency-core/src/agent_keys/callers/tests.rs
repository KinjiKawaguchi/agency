//! The property (docs/protocol.md, "Agent keys"): a grant that names addresses takes a call only from an address that is
//! one of them or inside one of their networks, and a grant that names none takes a call from anywhere. The proptest
//! compares `CallerRange::contains` with a model that reads the two addresses as strings of bits and compares their
//! first `prefix` characters, for every IPv4 and IPv6 address and prefix length it draws. Assumed: the caller's address
//! is the one the server gives (the peer's, or the tunnel's `CF-Connecting-IP` for a peer on the node's machine).
use super::*;
use proptest::prelude::*;
use std::net::{Ipv4Addr, Ipv6Addr};

#[test]
fn an_address_and_a_network_are_written_back_as_the_owner_would_read_them() {
    for (given, written) in [
        ("203.0.113.7", "203.0.113.7"),
        ("203.0.113.7/32", "203.0.113.7"),
        ("203.0.113.7/24", "203.0.113.0/24"),
        ("::ffff:203.0.113.7", "203.0.113.7"),
        ("2001:db8::1/48", "2001:db8::/48"),
        ("2001:DB8::1", "2001:db8::1"),
    ] {
        assert_eq!(
            CallerRange::parse(given).unwrap().to_string(),
            written,
            "{given}"
        );
    }
}

#[test]
fn what_is_not_an_address_or_a_prefix_in_range_is_refused() {
    for refused in [
        "",
        "anywhere",
        "203.0.113",
        "203.0.113.7/",
        "203.0.113.7/0",
        "203.0.113.7/33",
        "2001:db8::/129",
        "203.0.113.7/+8",
        "203.0.113.7/24/8",
        "work.example",
    ] {
        assert!(CallerRange::parse(refused).is_err(), "{refused}");
    }
}

#[test]
fn a_grant_with_addresses_takes_calls_from_them_only() {
    let callers = normalized(&["203.0.113.0/24".into(), "2001:db8:1::/48".into()]).unwrap();
    assert!(accepts(&callers, Some("203.0.113.7")));
    assert!(accepts(&callers, Some("2001:db8:1:2::9")));
    assert!(
        accepts(&callers, Some("::ffff:203.0.113.200")),
        "an IPv4 address written in IPv6"
    );
    assert!(!accepts(&callers, Some("198.51.100.7")));
    assert!(!accepts(&callers, Some("203.0.114.7")), "the next network");
    assert!(!accepts(&callers, Some("2001:db8:2::9")));
    assert!(
        !accepts(&callers, None),
        "a call whose address is not known"
    );
    assert!(!accepts(&callers, Some("not an address")));
    assert!(
        accepts(&[], Some("198.51.100.7")),
        "a grant that names none"
    );
    assert!(accepts(&[], None));
    assert!(
        !accepts(&["no such".into()], Some("198.51.100.7")),
        "an entry that does not parse accepts no one"
    );
}

#[test]
fn the_entries_are_kept_once_each_and_at_most_sixteen() {
    let given = [
        "203.0.113.7",
        " 203.0.113.7/32 ",
        "203.0.113.9/24",
        "203.0.113.0/24",
    ]
    .map(String::from);
    assert_eq!(
        normalized(&given).unwrap(),
        ["203.0.113.7", "203.0.113.0/24"]
    );
    let many: Vec<String> = (1..=MAX_CALLERS + 1)
        .map(|n| format!("198.51.100.{n}"))
        .collect();
    assert!(normalized(&many[..MAX_CALLERS]).is_ok());
    assert!(normalized(&many).is_err());
}

/// The model: the first `prefix` of the two addresses' bits, written out, are the same.
fn same_first_bits(one: &str, other: &str, prefix: u8) -> bool {
    one[..usize::from(prefix)] == other[..usize::from(prefix)]
}

proptest! {
    #[test]
    fn an_ipv4_caller_is_inside_exactly_when_its_first_bits_are_the_networks(network: u32, caller: u32, prefix in 1u8..=32) {
        let range = CallerRange::parse(&format!("{}/{prefix}", Ipv4Addr::from(network))).unwrap();
        let expected = same_first_bits(&format!("{network:032b}"), &format!("{caller:032b}"), prefix);
        prop_assert_eq!(range.contains(IpAddr::V4(caller.into())), expected);
        // The same bits as an IPv6 address (`::a.b.c.d`, not the mapped form) are of the other family.
        prop_assert!(!range.contains(IpAddr::V6(u128::from(caller).into())));
    }

    #[test]
    fn an_ipv6_caller_is_inside_exactly_when_its_first_bits_are_the_networks(network: u128, caller: u128, prefix in 1u8..=128) {
        prop_assume!(Ipv6Addr::from(network).to_ipv4_mapped().is_none() && Ipv6Addr::from(caller).to_ipv4_mapped().is_none());
        let range = CallerRange::parse(&format!("{}/{prefix}", Ipv6Addr::from(network))).unwrap();
        let expected = same_first_bits(&format!("{network:0128b}"), &format!("{caller:0128b}"), prefix);
        prop_assert_eq!(range.contains(IpAddr::V6(caller.into())), expected);
    }

    #[test]
    fn a_caller_near_the_network_is_taken_exactly_when_it_shares_the_prefix(network: u32, flip in 0u32..32, prefix in 1u8..=32) {
        // A caller one bit away from the network's address: inside exactly when that bit is past the prefix.
        let caller = network ^ (1 << (31 - flip));
        let callers = normalized(&[format!("{}/{prefix}", Ipv4Addr::from(network))]).unwrap();
        prop_assert_eq!(accepts(&callers, Some(&Ipv4Addr::from(caller).to_string())), flip >= u32::from(prefix));
    }
}
