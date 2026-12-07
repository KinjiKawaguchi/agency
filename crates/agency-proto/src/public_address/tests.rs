use super::*;
use std::net::{Ipv4Addr, Ipv6Addr};

fn public(text: &str) -> bool {
    is_public(text.parse().unwrap())
}

#[test]
fn only_addresses_on_the_public_internet_are_public() {
    for refused in [
        "127.0.0.1",
        "10.1.2.3",
        "172.16.0.1",
        "172.31.255.255",
        "192.168.1.1",
        "169.254.169.254",
        "0.0.0.0",
        "100.64.0.1",
        "100.127.255.255",
        "198.18.0.1",
        "192.0.0.1",
        "224.0.0.1",
        "255.255.255.255",
        "240.0.0.1",
        "192.0.2.1",
        "::1",
        "::",
        "fe80::1",
        "fc00::1",
        "fd12::1",
        "::ffff:127.0.0.1",
        "::ffff:10.0.0.1",
        "2001:db8::1",
        "2002:7f00:1::1",
        "2001::1",
        "2001:0:4136:e378:8000:63bf:3fff:fdd2",
        "2001:1ff:ffff:ffff:ffff:ffff:ffff:ffff",
        "ff02::1",
    ] {
        assert!(!public(refused), "{refused} is not public");
    }
    for accepted in [
        "8.8.8.8",
        "142.250.1.1",
        "172.32.0.1",
        "100.128.0.1",
        "2001:200::1",
        "2a00:1450::1",
        "2606:4700::1",
    ] {
        assert!(public(accepted), "{accepted} is public");
    }
}

// A property over generated addresses (agency#1944): an IPv4 address is public exactly when it is in none of the
// ranges below, written from the special-purpose registry (RFC 6890 and its updates), not from the code; and no IPv6
// form that carries an IPv4 address (mapped, compatible, NAT64, 6to4, Teredo), nor any IPv6 address outside global
// unicast or in the protocol assignments (`2001::/23`), is public, whatever the IPv4 address. What is assumed: the registry's ranges are the ones meant by "not public" in
// docs/protocol.md ("Plugins") and in web push.
use proptest::prelude::*;

/// The IPv4 ranges that are not on the public internet: (first address, prefix length).
const NOT_PUBLIC_V4: [([u8; 4], u8); 14] = [
    ([0, 0, 0, 0], 8),
    ([10, 0, 0, 0], 8),
    ([100, 64, 0, 0], 10),
    ([127, 0, 0, 0], 8),
    ([169, 254, 0, 0], 16),
    ([172, 16, 0, 0], 12),
    ([192, 0, 0, 0], 24),
    ([192, 0, 2, 0], 24),
    ([192, 168, 0, 0], 16),
    ([198, 18, 0, 0], 15),
    ([198, 51, 100, 0], 24),
    ([203, 0, 113, 0], 24),
    ([224, 0, 0, 0], 4),
    ([240, 0, 0, 0], 4),
];

fn range_of((first, prefix): ([u8; 4], u8)) -> (u32, u32) {
    let start = u32::from_be_bytes(first);
    let size = 1u32 << (32 - u32::from(prefix));
    (start, start + (size - 1))
}

fn is_in_a_range(address: u32) -> bool {
    NOT_PUBLIC_V4
        .iter()
        .map(|range| range_of(*range))
        .any(|(start, end)| (start..=end).contains(&address))
}

/// Any address, or one at the edge of a range: its first and last, and the ones just outside.
fn v4() -> impl Strategy<Value = u32> {
    let edges: Vec<u32> = NOT_PUBLIC_V4
        .iter()
        .flat_map(|range| {
            let (start, end) = range_of(*range);
            [start.wrapping_sub(1), start, end, end.wrapping_add(1)]
        })
        .collect();
    prop_oneof![any::<u32>(), proptest::sample::select(edges)]
}

/// The IPv6 forms that carry `v4`: mapped, compatible, NAT64 (`64:ff9b::/96`), 6to4 (`2002::/16`), and Teredo
/// (`2001::/32`) as its server and, inverted, as its client.
fn carried(v4: u32) -> [Ipv6Addr; 6] {
    let [a, b, c, d] = v4.to_be_bytes();
    let high = u16::from_be_bytes([a, b]);
    let low = u16::from_be_bytes([c, d]);
    [
        Ipv4Addr::from(v4).to_ipv6_mapped(),
        Ipv6Addr::new(0, 0, 0, 0, 0, 0, high, low),
        Ipv6Addr::new(0x64, 0xff9b, 0, 0, 0, 0, high, low),
        Ipv6Addr::new(0x2002, high, low, 0, 0, 0, 0, 1),
        Ipv6Addr::new(0x2001, 0, high, low, 0, 0, 0, 1),
        Ipv6Addr::new(0x2001, 0, 0x0808, 0x0808, 0x8000, 0, !high, !low),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    #[test]
    fn an_ipv4_address_is_public_exactly_when_it_is_in_no_special_range(address in v4()) {
        prop_assert_eq!(is_public(IpAddr::V4(Ipv4Addr::from(address))), !is_in_a_range(address));
    }

    #[test]
    fn no_ipv6_form_of_an_ipv4_address_is_public(address in v4()) {
        for form in carried(address) {
            prop_assert!(!is_public(IpAddr::V6(form)), "{form} is not public");
        }
    }

    #[test]
    fn no_ipv6_address_outside_global_unicast_is_public(segments in any::<[u16; 8]>()) {
        let address = Ipv6Addr::from(segments);
        if segments[0] & 0xe000 != 0x2000 {
            prop_assert!(!is_public(IpAddr::V6(address)), "{address} is not public");
        }
    }

    #[test]
    fn no_ipv6_address_of_the_protocol_assignments_is_public(low in any::<[u16; 7]>()) {
        let mut segments = [0x2001; 8];
        segments[1..].copy_from_slice(&low);
        segments[1] %= 0x0200;
        let address = Ipv6Addr::from(segments);
        prop_assert!(!is_public(IpAddr::V6(address)), "{address} is not public");
    }
}

#[test]
fn an_origin_that_spells_a_place_that_is_not_public_is_local() {
    for local in [
        "http://127.0.0.1:7",
        "https://127.0.0.1",
        "http://[::1]:8080",
        "https://[fe80::1]",
        "https://[::ffff:10.0.0.1]",
        "https://10.1.2.3",
        "https://192.168.0.10:8443",
        "https://169.254.169.254",
        "https://0.0.0.0",
        "https://localhost",
        "https://LOCALHOST:9",
        "https://localhost.",
        "https://app.localhost",
        "https://2130706433",
        "https://0x7f.1",
        "https://127.1",
        "https://010.0.0.1",
        "https://user@127.0.0.1",
    ] {
        assert!(names_a_local_place(local), "{local}");
    }
}

#[test]
fn an_origin_of_a_public_address_or_a_name_is_not_local() {
    for public in [
        "https://agency.example.com",
        "https://Agency.Example.com:8443",
        "https://8.8.8.8",
        "https://[2606:4700:4700::1111]",
        "http://node-1.example.net",
        "https://localhost.example.com",
        "https://a.b.c1",
    ] {
        assert!(!names_a_local_place(public), "{public}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    #[test]
    fn an_ipv4_literal_is_local_exactly_when_the_address_is_not_public(address in v4(), is_https in any::<bool>()) {
        let address = Ipv4Addr::from(address);
        let scheme = if is_https { "https" } else { "http" };
        prop_assert_eq!(
            names_a_local_place(&format!("{scheme}://{address}:7")),
            !is_public(IpAddr::V4(address))
        );
    }

    #[test]
    fn an_ipv6_literal_is_local_exactly_when_the_address_is_not_public(segments in any::<[u16; 8]>()) {
        let address = Ipv6Addr::from(segments);
        prop_assert_eq!(
            names_a_local_place(&format!("https://[{address}]")),
            !is_public(IpAddr::V6(address))
        );
    }

    #[test]
    fn no_ipv6_form_of_a_private_ipv4_address_is_a_public_origin(address in v4()) {
        for form in carried(address) {
            prop_assert!(names_a_local_place(&format!("https://[{form}]")), "{form}");
        }
    }
}
