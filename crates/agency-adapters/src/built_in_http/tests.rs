//! The connections of a plugin built into the node, against a fake host: that a redirect is not followed, that no
//! compressed body is taken, that the body is bounded, that the url stays at its origin, and that the key is in the one
//! header and nowhere in a url. (That no proxy is used is `tests/built_in_no_proxy.rs`, which sets the environment.)
use super::*;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Seen {
    targets: Mutex<Vec<String>>,
    headers: Mutex<Vec<HeaderMap>>,
}

/// A host that answers every path as `reply` says, and notes what it was asked.
async fn host(
    reply: impl Fn(&str) -> Response + Send + Sync + Clone + 'static,
) -> (u16, Arc<Seen>) {
    let seen = Arc::new(Seen::default());
    let app = Router::new()
        .fallback(get(
            move |State(seen): State<Arc<Seen>>, headers: HeaderMap, uri: Uri| {
                let reply = reply.clone();
                async move {
                    let target = uri.path_and_query().unwrap().as_str().to_owned();
                    seen.targets.lock().unwrap().push(target.clone());
                    seen.headers.lock().unwrap().push(headers);
                    reply(&target)
                }
            },
        ))
        .with_state(Arc::clone(&seen));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (port, seen)
}

fn client(port: u16) -> Https {
    Https::new(Origin::loopback_for_tests(port), Duration::from_secs(5)).unwrap()
}

#[tokio::test]
async fn a_redirect_is_a_reply_and_is_never_followed() {
    let (elsewhere, reached) = host(|_| "other".into_response()).await;
    let there = format!("http://127.0.0.1:{elsewhere}/stolen");
    let (port, _) =
        host(move |_| (StatusCode::FOUND, [("location", there.clone())], "").into_response()).await;
    let reply = client(port)
        .get(&["repos", "a"], &[], None, "application/json")
        .await
        .unwrap();
    assert_eq!(reply.status, 302);
    assert!(
        reached.targets.lock().unwrap().is_empty(),
        "the other origin was asked"
    );
}

#[tokio::test]
async fn an_encoded_body_is_refused_and_none_is_asked_for() {
    let (port, seen) = host(|_| {
        (
            StatusCode::OK,
            [("content-encoding", "gzip")],
            vec![0u8; 20],
        )
            .into_response()
    })
    .await;
    let outcome = client(port)
        .get(&["x"], &[], None, "application/json")
        .await;
    assert_eq!(outcome.unwrap_err(), Unread::Failed);
    let headers = seen.headers.lock().unwrap();
    assert_eq!(headers[0].get("accept-encoding").unwrap(), "identity");
}

#[test]
fn the_body_bound_is_256_kib() {
    assert_eq!(MAX_BODY, 262_144);
}

#[tokio::test]
async fn a_body_is_read_up_to_its_bound_and_one_byte_over_is_a_failure() {
    let (port, _) = host(|target| {
        let size = if target.ends_with("/at") {
            MAX_BODY
        } else {
            MAX_BODY + 1
        };
        (StatusCode::OK, vec![b'a'; size]).into_response()
    })
    .await;
    let https = client(port);
    let at = https.get(&["at"], &[], None, "text/plain").await.unwrap();
    assert_eq!(at.body.len(), MAX_BODY);
    let over = https.get(&["over"], &[], None, "text/plain").await;
    assert_eq!(over.unwrap_err(), Unread::TooLarge);
}

#[tokio::test]
async fn a_value_in_a_segment_stays_in_its_segment_and_the_key_is_in_the_header_alone() {
    let (port, seen) = host(|_| "{}".into_response()).await;
    let key = BuiltInKey::new("tok3n-value-123".into());
    let hostile = ["acme", "../../evil.example/x?y=1#z", "a b"];
    client(port)
        .get(&hostile, &[("q", "a&b=c")], Some(&key), "application/json")
        .await
        .unwrap();
    let targets = seen.targets.lock().unwrap();
    assert_eq!(targets.len(), 1);
    assert!(targets[0].starts_with("/acme/"), "{}", targets[0]);
    assert_eq!(targets[0].matches('/').count(), 3, "{}", targets[0]);
    assert!(!targets[0].contains("tok3n"), "the key is in no url");
    let headers = seen.headers.lock().unwrap();
    assert_eq!(
        headers[0].get("authorization").unwrap(),
        "Bearer tok3n-value-123"
    );
}

#[tokio::test]
async fn a_url_that_was_built_to_another_host_is_refused_before_anything_is_sent() {
    let (port, seen) = host(|_| "{}".into_response()).await;
    let mut origin = Origin::loopback_for_tests(port);
    // The working url was made wrong (its host is not the fixed one): the check must refuse it, not send it.
    origin.base = Url::parse(&format!("http://localhost:{port}/")).unwrap();
    let https = Https::new(origin, Duration::from_secs(5)).unwrap();
    let outcome = https.get(&["x"], &[], None, "application/json").await;
    assert_eq!(outcome.unwrap_err(), Unread::Failed);
    assert!(seen.targets.lock().unwrap().is_empty(), "nothing was sent");
}

#[test]
fn what_holds_an_origin_is_the_same_scheme_host_and_port_and_no_user() {
    let origin = Origin::https("api.example.com").unwrap();
    let url = |raw: &str| Url::parse(raw).unwrap();
    assert!(origin.holds(&url("https://api.example.com/a?b=c")));
    assert!(origin.holds(&url("https://api.example.com:443/a")));
    for other in [
        "http://api.example.com/a",
        "https://api.example.org/a",
        "https://api.example.com:8443/a",
        "https://user@api.example.com/a",
        "https://user:pw@api.example.com/a",
        "https://:pw@api.example.com/a",
        "https://api.example.com.evil.example/a",
    ] {
        assert!(!origin.holds(&url(other)), "{other}");
    }
}

#[test]
fn an_origin_is_a_host_name_over_https_and_nothing_more() {
    assert!(Origin::https("api.github.com").is_some());
    for bad in [
        "",
        "a.com/path",
        "a.com:8443",
        "user@a.com",
        "a.com?x=1",
        "a.com#f",
        "a b",
    ] {
        assert!(Origin::https(bad).is_none(), "{bad}");
    }
}

#[tokio::test]
async fn an_origin_that_is_not_the_testing_one_is_never_reached_over_plain_http() {
    let (port, seen) = host(|_| "{}".into_response()).await;
    let mut origin = Origin::loopback_for_tests(port);
    origin.is_for_tests = false;
    let https = Https::new(origin, Duration::from_secs(5)).unwrap();
    let outcome = https.get(&["x"], &[], None, "application/json").await;
    assert_eq!(outcome.unwrap_err(), Unread::Failed);
    assert!(seen.targets.lock().unwrap().is_empty());
}

fn lookup_of(addresses: Vec<&'static str>) -> (Lookup, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let lookup: Lookup = Arc::new(move |_, port| {
        counted.fetch_add(1, Ordering::SeqCst);
        let answer = addresses
            .iter()
            .map(|address| SocketAddr::new(address.parse().unwrap(), port))
            .collect();
        Box::pin(async move { Ok(answer) })
    });
    (lookup, calls)
}

fn origin(text: &str) -> Origin {
    Origin::parse_https(text).unwrap()
}

#[tokio::test]
async fn a_client_is_made_only_for_a_name_every_address_of_which_is_public_and_the_name_is_resolved_once(
) {
    let within = Duration::from_secs(1);
    for (answer, is_client) in [
        (vec!["93.184.216.34"], true),
        (vec!["93.184.216.34", "2606:4700::1111"], true),
        (vec!["127.0.0.1"], false),
        (vec!["93.184.216.34", "10.0.0.5"], false),
        (vec!["10.0.0.5", "93.184.216.34"], false),
        (vec!["2606:4700::1111", "::1"], false),
        (vec!["::ffff:127.0.0.1"], false),
        (vec![], false),
    ] {
        let (lookup, calls) = lookup_of(answer.clone());
        let client = Https::to_public(origin("https://ghe.example.com"), &lookup, within).await;
        assert_eq!(client.is_some(), is_client, "{answer:?}");
        assert_eq!(calls.load(Ordering::SeqCst), 1, "{answer:?}");
    }
}

#[tokio::test]
async fn an_address_the_origin_names_is_checked_without_a_lookup() {
    let within = Duration::from_secs(1);
    for (text, is_client) in [
        ("https://93.184.216.34", true),
        ("https://[2606:4700::1111]", true),
        ("https://127.0.0.1", false),
        ("https://[::1]", false),
        ("https://[::ffff:93.184.216.34]", false),
    ] {
        let (lookup, calls) = lookup_of(vec!["93.184.216.34"]);
        let client = Https::to_public(origin(text), &lookup, within).await;
        assert_eq!(client.is_some(), is_client, "{text}");
        assert_eq!(calls.load(Ordering::SeqCst), 0, "{text}");
    }
}

/// The client connects to the addresses it was given and to no second resolution of the name: a name nothing resolves
/// is reached at the address pinned for it.
#[tokio::test]
async fn the_client_connects_to_the_addresses_it_was_given() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let accepted = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&accepted);
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            counted.fetch_add(1, Ordering::SeqCst);
            drop(stream);
        }
    });
    let named = origin(&format!("https://pinned.invalid:{}", address.port()));
    let https = Https::connecting_to(
        named,
        reqwest::Client::builder(),
        &[address],
        Duration::from_secs(2),
    )
    .unwrap();
    let _ = https.get(&["repos"], &[], None, "text/plain").await;
    assert_eq!(accepted.load(Ordering::SeqCst), 1);
}

#[test]
fn a_url_is_held_only_when_its_path_starts_with_the_base_path_segment_by_segment() {
    let origin = Origin::https("ghe.example.com")
        .unwrap()
        .under(&["api", "v3"]);
    let url = |raw: &str| Url::parse(raw).unwrap();
    for held in [
        "https://ghe.example.com/api/v3",
        "https://ghe.example.com/api/v3/",
        "https://ghe.example.com/api/v3/repos/acme/app/pulls?page=2",
    ] {
        assert!(origin.holds(&url(held)), "{held}");
    }
    for outside in [
        "https://ghe.example.com/",
        "https://ghe.example.com/repos/acme/app/pulls",
        "https://ghe.example.com/api",
        "https://ghe.example.com/api/repos",
        "https://ghe.example.com/api/v3x/repos",
        "https://ghe.example.com/api/v30/repos",
        "https://ghe.example.com/API/v3/repos",
        "https://ghe.example.com/v3/api/repos",
        "https://ghe.example.com/x/api/v3/repos",
        "https://ghe.example.com/api%2Fv3/repos",
        "https://ghe.example.com/api/v3/../../repos",
        "https://ghe.example.org/api/v3/repos",
        "https://user@ghe.example.com/api/v3/repos",
    ] {
        assert!(!origin.holds(&url(outside)), "{outside}");
    }
}

#[tokio::test]
async fn a_call_goes_under_the_base_path_of_its_origin() {
    let (port, seen) = host(|_| "{}".into_response()).await;
    let origin = Origin::loopback_for_tests(port).under(&["api", "v3"]);
    let https = Https::new(origin, Duration::from_secs(5)).unwrap();
    https
        .get(
            &["repos", "..", "x"],
            &[("page", "1")],
            None,
            "application/json",
        )
        .await
        .unwrap();
    assert_eq!(*seen.targets.lock().unwrap(), ["/api/v3/repos/x?page=1"]);
}

/// The calls of GitHub's own API, with no base path: `https://api.github.com/repos/...`.
#[test]
fn the_calls_of_api_github_com_are_at_the_root() {
    let https = Https::new(
        Origin::https("api.github.com").unwrap(),
        Duration::from_secs(1),
    )
    .unwrap();
    let alerts = https.url(
        &["repos", "acme", "app", "dependabot", "alerts"],
        &[("state", "open"), ("per_page", "20"), ("after", "c1")],
    );
    assert_eq!(
        alerts.unwrap().as_str(),
        "https://api.github.com/repos/acme/app/dependabot/alerts?state=open&per_page=20&after=c1"
    );
    let pulls = https.url(
        &["repos", "acme", "app", "pulls"],
        &[("state", "open"), ("per_page", "10"), ("page", "1")],
    );
    assert_eq!(
        pulls.unwrap().as_str(),
        "https://api.github.com/repos/acme/app/pulls?state=open&per_page=10&page=1"
    );
}
