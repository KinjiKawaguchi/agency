//! Where the maintenance plugin's token goes: the origin an entry names is taken only as an `https` origin that is not
//! a place off the public internet, and is connected to only at addresses resolved once, every one of them public;
//! the token reaches that host and no other, whatever a reply says.
use super::tests::host;
use super::*;
use crate::public_address::Lookup;
use axum::http::{header, StatusCode};
use axum::response::IntoResponse;
use proptest::prelude::*;
use serde_json::json;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const TOKEN: &str = "ghp_tok3n_value";
const PUBLIC_V4: &str = "93.184.216.34";

fn origin_setting(text: &str) -> BTreeMap<String, SettingValue> {
    BTreeMap::from([(
        host::API_ORIGIN.to_owned(),
        SettingValue::Text(text.to_owned()),
    )])
}

fn named(text: &str) -> Result<Option<Origin>, String> {
    named_origin(&origin_setting(text))
}

fn request(settings: BTreeMap<String, SettingValue>) -> ReadRequest {
    let mut all = settings;
    all.insert(
        "repos".to_owned(),
        SettingValue::Lines(vec!["acme/app".to_owned()]),
    );
    ReadRequest::new(
        Id::parse("acme").unwrap(),
        Id::parse("app").unwrap(),
        all,
        agency_proto::Timestamp::parse("2026-12-08T00:00:00Z").unwrap(),
    )
}

async fn read(plugin: &Maintenance, settings: BTreeMap<String, SettingValue>) -> Result<(), ()> {
    let key = BuiltInKey::new(TOKEN.to_owned());
    plugin
        .read(&request(settings), &[key])
        .await
        .map(|_| ())
        .map_err(|_| ())
}

#[test]
fn an_origin_is_https_with_a_host_and_nothing_after_it() {
    for good in [
        "https://ghe.example.com",
        "https://ghe.example.com/",
        "https://GHE.example.com",
        "https://ghe.example.com:8443",
        "https://api.acme.ghe.com",
        "https://93.184.216.34",
        "https://[2606:4700::1111]",
        "https://ghe.example.com/api/v3",
    ] {
        assert!(matches!(named(good), Ok(Some(_))), "{good}");
    }
    for bad in [
        "",
        "ghe.example.com",
        "http://ghe.example.com",
        "HTTPS://ghe.example.com",
        "ftp://ghe.example.com",
        "https://",
        "https:///",
        "https://user@ghe.example.com",
        "https://user:pass@ghe.example.com",
        "https://ghe.example.com//",
        "https://ghe.example.com/.",
        "https://ghe.example.com/..",
        "https://ghe.example.com?x=1",
        "https://ghe.example.com/?",
        "https://ghe.example.com#a",
        "https://ghe.example.com\\",
        "https://ghe.example.com\\@evil.example",
        "https://evil.example\\@ghe.example.com",
        "https://ghe.example.com:99999",
        "https://ghe.example.com:",
        "https://ghe.exa mple.com",
        " https://ghe.example.com",
        "https://ghe.example.com ",
        "https://ghe.example.com\n",
        "https://ghe.example.com\u{200b}",
        "https://ghe%2eexample.com",
    ] {
        assert!(named(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn an_origin_that_spells_a_place_off_the_internet_stops_the_node_and_its_words_hold_no_value() {
    for local in [
        "https://localhost",
        "https://LOCALHOST:8443",
        "https://api.localhost",
        "https://127.0.0.1",
        "https://127.1",
        "https://2130706433",
        "https://0x7f.1",
        "https://10.0.0.5",
        "https://172.16.0.1",
        "https://192.168.1.1",
        "https://169.254.169.254",
        "https://100.64.0.1",
        "https://0.0.0.0",
        "https://[::1]",
        "https://[::]",
        "https://[::ffff:127.0.0.1]",
        "https://[::ffff:93.184.216.34]",
        "https://[fe80::1]",
        "https://[fd00::1]",
        "https://[2001:db8::1]",
    ] {
        let words = named(local).expect_err(local);
        assert_eq!(
            words, ".api-origin names an address that is not on the public internet",
            "{local}"
        );
        assert!(!words.contains("127") && !words.contains("localhost"));
    }
    let other = BTreeMap::from([(
        host::API_ORIGIN.to_owned(),
        SettingValue::Lines(vec!["https://ghe.example.com".to_owned()]),
    )]);
    assert_eq!(
        named_origin(&other).err().as_deref(),
        Some(".api-origin is not text")
    );
    assert!(matches!(named_origin(&BTreeMap::new()), Ok(None)));
}

proptest! {
    /// An address written in the origin is accepted exactly when it is public: the ranges named here are written
    /// from the registries, not taken from `is_public`.
    #[test]
    fn an_origin_that_is_an_ipv4_address_is_taken_only_when_it_is_public(
        a in 0u8..=255, b in 0u8..=255, c in 0u8..=255, d in 0u8..=255
    ) {
        let off = a == 0 || a == 10 || a == 127 || a >= 224
            || (a == 100 && (64..128).contains(&b))
            || (a == 169 && b == 254)
            || (a == 172 && (16..32).contains(&b))
            || (a == 192 && b == 168)
            || (a == 192 && b == 0 && (c == 0 || c == 2))
            || (a == 198 && (b == 18 || b == 19 || (b == 51 && c == 100)))
            || (a == 203 && b == 0 && c == 113);
        let accepted = named(&format!("https://{a}.{b}.{c}.{d}")).is_ok();
        prop_assert_eq!(accepted, !off);
    }

    /// The same for IPv6: only a global address outside the ranges that are documentation or hold an IPv4 address; an
    /// IPv4-mapped form is never taken, whichever IPv4 address it holds.
    #[test]
    fn an_origin_that_is_an_ipv6_address_is_taken_only_when_it_is_global(
        first in 0u16..=0xffff, rest in proptest::array::uniform7(0u16..=0xffff)
    ) {
        let segments = [first, rest[0], rest[1], rest[2], rest[3], rest[4], rest[5], rest[6]];
        let text = format!("https://[{}]", Ipv6Addr::from(segments));
        let is_global = first & 0xe000 == 0x2000
            && !(first == 0x2001 && (rest[0] == 0x0db8 || rest[0] < 0x0200))
            && first != 0x2002;
        prop_assert_eq!(named(&text).is_ok(), is_global, "{}", text);
    }

    #[test]
    fn an_ipv4_mapped_origin_is_never_taken(a in 0u8..=255, b in 0u8..=255, c in 0u8..=255, d in 0u8..=255) {
        let mapped = Ipv4Addr::new(a, b, c, d).to_ipv6_mapped();
        let text = format!("https://[{mapped}]");
        prop_assert!(named(&text).is_err());
    }

    /// A text with anything after the host (a path, a query, a fragment, user information) is no origin, but for the
    /// one base path of an Enterprise Server's API.
    #[test]
    fn a_host_with_anything_after_it_is_no_origin(
        tail in "[/?#@:\\\\][a-z0-9/._-]{0,12}"
    ) {
        let text = format!("https://ghe.example.com{tail}");
        // A port is `:` and digits that make a port, with the one closing `/` an origin may have.
        let port = tail.strip_suffix('/').unwrap_or(&tail).strip_prefix(':');
        let is_port = port.is_some_and(|digits| {
            !digits.is_empty()
                && digits.chars().all(|c| c.is_ascii_digit())
                && digits.parse::<u32>().is_ok_and(|number| number <= 65535)
        });
        let is_slash = tail == "/";
        let is_api_path = tail == "/api/v3";
        prop_assert_eq!(named(&text).is_ok(), is_port || is_slash || is_api_path, "{}", text);
    }
}

/// A resolver that answers `addresses` to every name and counts its calls.
fn lookup_of(addresses: Vec<IpAddr>) -> (Lookup, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let lookup: Lookup = Arc::new(move |_, port| {
        counted.fetch_add(1, Ordering::SeqCst);
        let answer = addresses
            .iter()
            .map(|address| SocketAddr::new(*address, port))
            .collect();
        Box::pin(async move { Ok(answer) })
    });
    (lookup, calls)
}

/// A listener that counts the connections made to it and answers none.
async fn counting_listener() -> (u16, Arc<AtomicUsize>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let accepted = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&accepted);
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            counted.fetch_add(1, Ordering::SeqCst);
            drop(stream);
        }
    });
    (port, accepted)
}

fn ip(text: &str) -> IpAddr {
    text.parse().unwrap()
}

/// What a name's answer holds is every address of it that must be public, in any order and any mix.
#[tokio::test]
async fn a_name_that_resolves_to_an_address_off_the_internet_is_not_connected_to() {
    let loopback = "127.0.0.1";
    let cases: Vec<(&str, Vec<IpAddr>)> = vec![
        ("loopback only", vec![ip(loopback)]),
        ("private only", vec![ip("10.0.0.5")]),
        ("link-local metadata address", vec![ip("169.254.169.254")]),
        ("public then private", vec![ip(PUBLIC_V4), ip(loopback)]),
        ("private then public", vec![ip(loopback), ip(PUBLIC_V4)]),
        (
            "public and two private",
            vec![ip(PUBLIC_V4), ip("10.1.1.1"), ip(loopback)],
        ),
        ("ipv6 loopback", vec![ip("::1")]),
        ("ipv6 unique local", vec![ip("fd00::1")]),
        ("ipv6 link-local", vec![ip("fe80::1")]),
        ("ipv4-mapped loopback", vec![ip("::ffff:127.0.0.1")]),
        ("ipv4-mapped public", vec![ip("::ffff:93.184.216.34")]),
        (
            "public ipv6 then ipv6 private",
            vec![ip("2606:4700::1111"), ip("fd00::1")],
        ),
        ("no address", vec![]),
    ];
    for (name, addresses) in cases {
        let (port, accepted) = counting_listener().await;
        let (lookup, calls) = lookup_of(addresses);
        let plugin = Maintenance::of_github().with_lookup(lookup);
        let setting = origin_setting(&format!("https://ghe.example.com:{port}"));
        assert_eq!(read(&plugin, setting).await, Err(()), "{name}");
        // Give a connection that should not have been made time to arrive.
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(accepted.load(Ordering::SeqCst), 0, "{name}: connected");
        assert_eq!(calls.load(Ordering::SeqCst), 1, "{name}: resolved once");
    }
}

#[tokio::test]
async fn a_name_that_cannot_be_resolved_is_not_connected_to() {
    let lookup: Lookup =
        Arc::new(|_, _| Box::pin(async { Err(std::io::Error::other("no such name")) }));
    let plugin = Maintenance::of_github().with_lookup(lookup);
    let setting = origin_setting("https://ghe.example.com");
    assert_eq!(read(&plugin, setting).await, Err(()));
}

/// An origin that cannot be taken is no reason to read the default one: nothing is read.
#[tokio::test]
async fn an_origin_that_cannot_be_taken_reads_nothing_and_never_the_default_host() {
    let (default_port, by_default) = host(|_| StatusCode::OK.into_response()).await;
    let plugin = Maintenance::reading(Origin::loopback_for_tests(default_port));
    for bad in [
        "https://127.0.0.1",
        "http://ghe.example.com",
        "https://ghe.example.com/x",
    ] {
        assert_eq!(read(&plugin, origin_setting(bad)).await, Err(()), "{bad}");
    }
    assert!(by_default.targets().is_empty());
}

/// The default origin, with no entry setting, is resolved and checked as a named one is.
#[tokio::test]
async fn the_default_origin_is_checked_too() {
    let (lookup, calls) = lookup_of(vec![ip("10.0.0.5")]);
    let plugin = Maintenance::of_github().with_lookup(lookup);
    assert_eq!(read(&plugin, BTreeMap::new()).await, Err(()));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

/// A reply that names another host, by redirect or by a link, sends the token nowhere but to the named host.
#[tokio::test]
async fn the_token_reaches_the_host_the_entry_names_and_no_other_whatever_a_reply_says() {
    let (other_port, other) = host(|_| StatusCode::OK.into_response()).await;
    let elsewhere = "https://other.example.com";
    let (named_port, named_host) = host(move |target| {
        if target.contains("/dependabot/alerts") {
            (
                StatusCode::FOUND,
                [(header::LOCATION, format!("{elsewhere}/stolen"))],
            )
                .into_response()
        } else {
            (
                StatusCode::OK,
                [(
                    header::LINK,
                    format!("<{elsewhere}/repos/acme/app/pulls?page=2>; rel=\"next\""),
                )],
                json!([]).to_string(),
            )
                .into_response()
        }
    })
    .await;
    let (default_port, by_default) = host(|_| StatusCode::OK.into_response()).await;
    let plugin = Maintenance::reading(Origin::loopback_for_tests(default_port))
        .with_stand_in("named.example.com", named_port)
        .with_stand_in("other.example.com", other_port);
    let _ = read(&plugin, origin_setting("https://named.example.com")).await;
    let reached = named_host.targets();
    assert!(!reached.is_empty(), "the named host was read");
    assert!(reached
        .iter()
        .all(|target| target.starts_with("/repos/acme/app/")));
    assert!(
        other.targets().is_empty(),
        "no redirect and no link is followed"
    );
    assert!(
        by_default.targets().is_empty(),
        "the default host is not read when one is named"
    );
    let bearer = Some(format!("Bearer {TOKEN}"));
    assert!(named_host.authorizations().iter().all(|one| *one == bearer));
    assert!(other.authorizations().is_empty());
}

/// Without the setting the default origin is the one read, and a named origin is never mixed with it.
#[tokio::test]
async fn without_the_setting_the_default_origin_is_read() {
    let (default_port, by_default) = host(|_| StatusCode::OK.into_response()).await;
    let (named_port, named_host) = host(|_| StatusCode::OK.into_response()).await;
    let plugin = Maintenance::reading(Origin::loopback_for_tests(default_port))
        .with_stand_in("named.example.com", named_port);
    let _ = read(&plugin, BTreeMap::new()).await;
    assert!(!by_default.targets().is_empty());
    assert!(named_host.targets().is_empty());
}

#[test]
fn the_entry_is_checked_for_its_origin_when_the_node_starts() {
    let plugin = Maintenance::of_github();
    let mut settings = origin_setting("https://ghe.example.com");
    assert_eq!(plugin.check_settings(&settings), Ok(()));
    settings.insert(
        "repos".to_owned(),
        SettingValue::Lines(vec!["acme/app".to_owned()]),
    );
    assert_eq!(plugin.check_settings(&settings), Ok(()));
    let off = origin_setting("https://10.0.0.5");
    assert_eq!(
        plugin.check_settings(&off),
        Err(".api-origin names an address that is not on the public internet".to_owned())
    );
    let path = origin_setting("https://ghe.example.com/api/v4");
    assert!(plugin
        .check_settings(&path)
        .unwrap_err()
        .starts_with(".api-origin is not an https origin"));
}
