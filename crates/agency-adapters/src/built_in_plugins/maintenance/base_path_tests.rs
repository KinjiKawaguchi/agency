//! The base path an entry's `api-origin` may carry, for a GitHub Enterprise Server's API: the setting takes `/api/v3`
//! and no other path, every call goes under it on the one origin the entry names, and no reply moves a call that
//! carries the token to another origin or to a path of that origin outside the base path.
use super::tests::{alert, host, ok, pull, Seen};
use super::*;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use proptest::prelude::*;
use serde_json::json;

const TOKEN: &str = "ghp_tok3n_value";
const NAMED: &str = "named.example.com";
const ALERTS: &str = "repos/acme/app/dependabot/alerts?state=open&per_page=20";
const PULLS: &str = "repos/acme/app/pulls?state=open&per_page=10";

fn origin_setting(text: &str) -> BTreeMap<String, SettingValue> {
    BTreeMap::from([(
        host::API_ORIGIN.to_owned(),
        SettingValue::Text(text.to_owned()),
    )])
}

fn request(origin: &str) -> ReadRequest {
    let mut settings = origin_setting(origin);
    settings.insert(
        "repos".to_owned(),
        SettingValue::Lines(vec!["acme/app".to_owned()]),
    );
    ReadRequest::new(
        Id::parse("acme").unwrap(),
        Id::parse("app").unwrap(),
        settings,
        agency_proto::Timestamp::parse("2026-12-08T00:00:00Z").unwrap(),
    )
}

/// A read of `acme/app` with the entry naming `origin`, the named host being the fake on `port`.
async fn read_named(port: u16, other_port: u16, origin: &str) {
    let plugin = Maintenance::of_github()
        .with_stand_in(NAMED, port)
        .with_stand_in("other.example.com", other_port);
    let key = BuiltInKey::new(TOKEN.to_owned());
    let _ = plugin.read(&request(origin), &[key]).await;
}

/// Every request the named host was asked carries the token, and is under `prefix`.
fn assert_token_only_under(seen: &Seen, prefix: &str) {
    let targets = seen.targets();
    assert!(!targets.is_empty(), "the named host was read");
    for target in &targets {
        assert!(target.starts_with(prefix), "{target} is not under {prefix}");
    }
    let bearer = Some(format!("Bearer {TOKEN}"));
    assert!(seen.authorizations().iter().all(|one| *one == bearer));
}

#[test]
fn the_setting_takes_the_api_path_of_an_enterprise_server_and_no_other_path() {
    for good in [
        "https://ghe.example.com/api/v3",
        "https://ghe.example.com:8443/api/v3",
        "https://ghe.example.com",
        "https://ghe.example.com/",
    ] {
        assert!(
            matches!(named_origin(&origin_setting(good)), Ok(Some(_))),
            "{good}"
        );
    }
    let refused = [
        "/api/v3/",
        "/api/v4",
        "/API/v3",
        "/api/V3",
        "/api",
        "/v3",
        "/api/v3x",
        "/api/v30",
        "/x/api/v3",
        "/api/v3/..",
        "/api/v3/../x",
        "/api/./v3",
        "/./api/v3",
        "/api/v3/.",
        "//api/v3",
        "/api//v3",
        "/api/%76%33",
        "/api/v3%2F..",
        "/%61pi/v3",
        "/api\\v3",
        "\\api/v3",
        "/api/v3?x=1",
        "/api/v3?",
        "/api/v3#f",
        "/api/v3 ",
        "/api/\u{7}v3",
        "/api/v3\n",
        ":/api/v3",
    ];
    for tail in refused {
        let text = format!("https://ghe.example.com{tail}");
        let words = named_origin(&origin_setting(&text)).expect_err(&text);
        assert!(
            words.starts_with(".api-origin is not an https origin"),
            "{text:?}: {words}"
        );
        assert!(!words.contains("ghe.example"), "{words}");
    }
    for text in [
        "https://user@ghe.example.com/api/v3",
        "https://user:pw@ghe.example.com/api/v3",
        "http://ghe.example.com/api/v3",
    ] {
        let words = named_origin(&origin_setting(text)).expect_err(text);
        assert!(
            !words.contains("ghe.example") && !words.contains("user@"),
            "{words}"
        );
    }
    let local = named_origin(&origin_setting("https://10.0.0.5/api/v3"));
    assert_eq!(
        local.unwrap_err(),
        ".api-origin names an address that is not on the public internet"
    );
}

#[test]
fn the_base_path_of_an_origin_is_its_two_segments_or_none() {
    let with_path = named_origin(&origin_setting("https://ghe.example.com/api/v3"));
    assert_eq!(with_path.unwrap().unwrap().base_path(), ["api", "v3"]);
    let bare = named_origin(&origin_setting("https://ghe.example.com/"));
    assert!(bare.unwrap().unwrap().base_path().is_empty());
}

/// One edit of the text around the path: a character inserted, removed or changed.
fn edited(tail: &str, at: usize, kind: u8, with: char) -> String {
    let mut chars: Vec<char> = tail.chars().collect();
    let at = at % (chars.len() + 1);
    match kind % 3 {
        0 => chars.insert(at, with),
        1 if at < chars.len() => {
            chars.remove(at);
        }
        _ if at < chars.len() => chars[at] = with,
        _ => chars.push(with),
    }
    chars.into_iter().collect()
}

proptest! {
    /// A text is taken only when it is one of the accepted forms byte for byte, and a refusal never holds the text.
    #[test]
    fn a_text_is_taken_only_when_it_is_an_accepted_form_byte_for_byte(
        port in proptest::option::of(1u16..),
        edits in proptest::collection::vec(
            (0usize..16, 0u8..3, proptest::sample::select(vec![
                '/', '.', '%', '\\', '?', '#', '@', ':', ' ', '\n', '\t', 'a', 'A', 'p', 'i', 'v', 'V', '3', '0',
                'x', '2', 'F', '\u{200b}',
            ])),
            0..4,
        )
    ) {
        // The `/` that ends the host is kept, so that an edit is of the path and never makes another host name.
        let path = edits
            .iter()
            .fold("api/v3".to_owned(), |path, (at, kind, with)| edited(&path, *at, *kind, *with));
        let authority = port.map_or("ghe.example.com".to_owned(), |port| format!("ghe.example.com:{port}"));
        let text = format!("https://{authority}/{path}");
        let is_form = path == "api/v3" || path.is_empty();
        match named_origin(&origin_setting(&text)) {
            Ok(_) => prop_assert!(is_form, "{:?} was taken", text),
            Err(words) => {
                prop_assert!(!is_form, "{:?} was refused", text);
                prop_assert!(!words.contains("ghe.example"), "{}", words);
            }
        }
    }
}

/// A fake GitHub under `base`: two pages of alerts by cursor and two of pull requests by number; anything outside
/// `base` is a 404.
fn paged_under(base: &'static str) -> impl Fn(&str) -> Response + Clone {
    move |target: &str| {
        let Some(call) = target.strip_prefix(base) else {
            return StatusCode::NOT_FOUND.into_response();
        };
        if call == ALERTS {
            let next = format!("<https://{NAMED}{base}{ALERTS}&after=c1>; rel=\"next\"");
            return (
                StatusCode::OK,
                [(header::LINK, next)],
                json!([alert("high")]).to_string(),
            )
                .into_response();
        }
        if call.starts_with("repos/acme/app/dependabot/alerts") {
            return ok(json!([alert("low")]));
        }
        if call == format!("{PULLS}&page=1") {
            return ok(json!(vec![
                pull("dependabot[bot]", "2026-12-01T00:00:00Z");
                10
            ]));
        }
        ok(json!([]))
    }
}

fn sorted(mut targets: Vec<String>) -> Vec<String> {
    targets.sort();
    targets
}

#[tokio::test]
async fn under_api_v3_both_calls_and_every_page_go_under_the_base_path() {
    let (port, seen) = host(paged_under("/api/v3/")).await;
    let (other_port, other) = host(|_| StatusCode::OK.into_response()).await;
    read_named(port, other_port, &format!("https://{NAMED}/api/v3")).await;
    assert_eq!(
        sorted(seen.targets()),
        [
            format!("/api/v3/{ALERTS}"),
            format!("/api/v3/{ALERTS}&after=c1"),
            format!("/api/v3/{PULLS}&page=1"),
            format!("/api/v3/{PULLS}&page=2"),
        ]
    );
    assert_token_only_under(&seen, "/api/v3/repos/acme/app/");
    assert!(other.targets().is_empty());
}

#[tokio::test]
async fn at_the_origin_alone_both_calls_go_to_the_root() {
    let (port, seen) = host(paged_under("/")).await;
    let (other_port, _) = host(|_| StatusCode::OK.into_response()).await;
    read_named(port, other_port, &format!("https://{NAMED}")).await;
    assert_eq!(
        sorted(seen.targets()),
        [
            format!("/{ALERTS}"),
            format!("/{ALERTS}&after=c1"),
            format!("/{PULLS}&page=1"),
            format!("/{PULLS}&page=2"),
        ]
    );
}

/// A redirect of either call, to the same host outside the base path, to its root or to another host, is a reply
/// that is not read: nothing is asked at its target, with the token or without.
#[tokio::test]
async fn a_redirect_out_of_the_base_path_or_the_origin_is_not_followed() {
    let (other_port, other) = host(|_| StatusCode::OK.into_response()).await;
    let other_origin = format!("127.0.0.1:{other_port}");
    let locations = [
        "/repos/acme/app/pulls".to_owned(),
        "/api/v3x/repos/acme/app/pulls".to_owned(),
        "/".to_owned(),
        format!("http://{other_origin}/api/v3/repos/acme/app/pulls"),
        format!("//{other_origin}/api/v3/repos/acme/app/pulls"),
        "https://other.example.com/api/v3/repos/acme/app/pulls".to_owned(),
    ];
    for code in [301, 302, 307, 308] {
        for location in &locations {
            let location = location.clone();
            let (port, seen) = host(move |_| {
                let status = StatusCode::from_u16(code).unwrap();
                (status, [(header::LOCATION, location.clone())]).into_response()
            })
            .await;
            read_named(port, other_port, &format!("https://{NAMED}/api/v3")).await;
            assert_eq!(
                seen.targets().len(),
                2,
                "{code}: one request of each call, no more"
            );
            assert_token_only_under(&seen, "/api/v3/repos/acme/app/");
        }
    }
    assert!(other.targets().is_empty(), "the other host was asked");
}

/// A `Link` naming the same host outside the base path, or another host, gives at most its cursor: the next page is
/// asked on the base path with that cursor, and nothing is asked at the link's own path or host.
#[tokio::test]
async fn a_link_out_of_the_base_path_or_the_origin_gives_only_its_cursor() {
    let (other_port, other) = host(|_| StatusCode::OK.into_response()).await;
    let alerts_path = "/repos/acme/app/dependabot/alerts";
    for link in [
        format!("https://{NAMED}{alerts_path}?after=abc"),
        format!("http://127.0.0.1:{other_port}/api/v3{alerts_path}?after=abc"),
        format!("https://other.example.com/api/v3{alerts_path}?after=abc"),
    ] {
        let (port, seen) = host(move |target| {
            let is_first = target == format!("/api/v3/{ALERTS}");
            if !is_first {
                return ok(json!([]));
            }
            let next = format!("<{link}>; rel=\"next\"");
            (
                StatusCode::OK,
                [(header::LINK, next)],
                json!([]).to_string(),
            )
                .into_response()
        })
        .await;
        read_named(port, other_port, &format!("https://{NAMED}/api/v3")).await;
        assert_eq!(
            sorted(seen.targets()),
            [
                format!("/api/v3/{ALERTS}"),
                format!("/api/v3/{ALERTS}&after=abc"),
                format!("/api/v3/{PULLS}&page=1"),
            ]
        );
        assert_token_only_under(&seen, "/api/v3/repos/acme/app/");
    }
    assert!(other.targets().is_empty(), "the other host was asked");
}

#[test]
fn without_the_setting_the_origin_is_github_with_no_base_path() {
    let plugin = Maintenance::of_github();
    assert_eq!(
        plugin.default_origin,
        Origin::https("api.github.com").unwrap()
    );
    assert!(plugin.default_origin.base_path().is_empty());
}
