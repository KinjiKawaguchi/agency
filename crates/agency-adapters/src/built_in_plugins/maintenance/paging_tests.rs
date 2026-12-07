//! How the maintenance plugin pages the two lists of GitHub: the alerts by the cursor of the `Link` header on the same
//! fixed path, the pull requests by page number; and that a list is never counted short.
use super::tests::{alert, host, measure, ok, plugin, pull, read, table};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

const NEXT: &str = "https://api.github.com/repos/acme/app/dependabot/alerts?state=open&per_page=20";

fn query_of<'a>(target: &'a str, name: &str) -> Option<&'a str> {
    let query = target.split_once('?')?.1;
    query
        .split('&')
        .find_map(|pair| pair.strip_prefix(&format!("{name}=")))
}

fn with_next(mut response: Response, link: String) -> Response {
    response.headers_mut().insert("link", link.parse().unwrap());
    response
}

/// A fake whose alerts are `total` critical ones, in pages of the size asked (at most `cap`) with the cursor `c<n>`, `n`
/// being how many came before; the pull requests are none.
fn alerts_in_pages(total: usize, cap: usize) -> impl Fn(&str) -> Response + Clone {
    move |target: &str| {
        if !target.contains("/dependabot/alerts") {
            return ok(json!([]));
        }
        let before = query_of(target, "after").map_or(0, |cursor| cursor[1..].parse().unwrap());
        let size = query_of(target, "per_page")
            .unwrap()
            .parse::<usize>()
            .unwrap()
            .min(cap);
        let here = total.saturating_sub(before).min(size);
        let response = ok(json!(vec![alert("critical"); here]));
        if before + here < total {
            return with_next(
                response,
                format!("<{NEXT}&after=c{}>; rel=\"next\"", before + here),
            );
        }
        response
    }
}

fn alert_requests(seen: &super::tests::Seen) -> Vec<String> {
    seen.targets()
        .into_iter()
        .filter(|one| one.contains("/alerts"))
        .collect()
}

#[tokio::test]
async fn the_alerts_are_read_by_the_cursor_of_the_next_link_on_the_same_path() {
    let (port, seen) = host(alerts_in_pages(45, usize::MAX)).await;
    let answer = read(&plugin(port), &["acme/app"]).await;
    assert_eq!(measure(&answer, "urgent-alerts").unwrap().0, "45");
    let base = "/repos/acme/app/dependabot/alerts?state=open&per_page=20";
    let expected = [
        base.to_owned(),
        format!("{base}&after=c20"),
        format!("{base}&after=c40"),
    ];
    assert_eq!(alert_requests(&seen), expected);
}

#[tokio::test]
async fn a_host_that_gives_pages_shorter_than_asked_is_read_to_the_end_by_its_links() {
    let (port, _) = host(alerts_in_pages(12, 5)).await;
    let answer = read(&plugin(port), &["acme/app"]).await;
    assert_eq!(measure(&answer, "urgent-alerts").unwrap().0, "12");
}

#[tokio::test]
async fn only_the_cursor_of_a_link_is_used_never_its_host_or_path() {
    let (elsewhere, reached) = host(|_| ok(json!([alert("critical")]))).await;
    let (port, seen) = host(move |target: &str| match query_of(target, "after") {
        None if target.contains("/dependabot/alerts") => {
            let link = format!("<http://127.0.0.1:{elsewhere}/steal?after=abc>; rel=\"next\"");
            with_next(ok(json!([alert("high")])), link)
        }
        _ => ok(json!([])),
    })
    .await;
    let answer = read(&plugin(port), &["acme/app"]).await;
    assert!(reached.targets().is_empty(), "the other origin was asked");
    assert_eq!(measure(&answer, "urgent-alerts").unwrap().0, "1");
    let second = "/repos/acme/app/dependabot/alerts?state=open&per_page=20&after=abc";
    assert!(alert_requests(&seen).contains(&second.to_owned()));
}

#[tokio::test]
async fn a_next_link_with_no_cursor_that_can_be_sent_leaves_the_alerts_not_read() {
    let long = "a".repeat(513);
    let links = [
        "<https://api.github.com/x?page=2>; rel=\"next\"".to_owned(),
        "<https://api.github.com/x?after=>; rel=\"next\"".to_owned(),
        "<https://api.github.com/x?after=a%26state%3Dclosed>; rel=\"next\"".to_owned(),
        "<https://api.github.com/x?after=a%20b>; rel=\"next\"".to_owned(),
        "<https://api.github.com/x?after=%C3%A9>; rel=\"next\"".to_owned(),
        format!("<https://api.github.com/x?after={long}>; rel=\"next\""),
        "<not a url>; rel=\"next\"".to_owned(),
    ];
    for link in links {
        let served = link.clone();
        let (port, seen) = host(move |target: &str| {
            if target.contains("/dependabot/alerts") {
                with_next(ok(json!([alert("critical")])), served.clone())
            } else {
                ok(json!([]))
            }
        })
        .await;
        let answer = read(&plugin(port), &["acme/app"]).await;
        assert!(measure(&answer, "urgent-alerts").is_none(), "{link}");
        assert_eq!(
            alert_requests(&seen).len(),
            1,
            "{link}: nothing was sent on"
        );
    }
}

#[tokio::test]
async fn a_list_longer_than_the_pages_it_reads_is_not_read_short() {
    let (port, seen) = host(alerts_in_pages(20 * 21, usize::MAX)).await;
    let answer = read(&plugin(port), &["acme/app"]).await;
    assert!(measure(&answer, "urgent-alerts").is_none());
    assert_eq!(alert_requests(&seen).len(), 20);
}

#[tokio::test]
async fn a_later_page_that_fails_or_is_over_the_bound_leaves_the_whole_list_not_read() {
    let over_the_bound = " ".repeat(256 * 1024 + 1);
    let later = [
        ("over 256 KiB", StatusCode::OK, over_the_bound),
        (
            "a failure",
            StatusCode::INTERNAL_SERVER_ERROR,
            "[]".to_owned(),
        ),
        ("not a list", StatusCode::OK, "{}".to_owned()),
    ];
    for (what, code, text) in later {
        let (port, _) = host(move |target: &str| {
            if !target.contains("/dependabot/alerts") {
                return ok(json!([pull("renovate[bot]", "2026-12-07T00:00:00Z")]));
            }
            if query_of(target, "after").is_none() {
                let page = ok(json!(vec![alert("critical"); 20]));
                return with_next(page, format!("<{NEXT}&after=c20>; rel=\"next\""));
            }
            (code, text.clone()).into_response()
        })
        .await;
        let answer = read(&plugin(port), &["acme/app"]).await;
        let (rows, _) = table(&answer);
        assert_eq!(rows[0][1], "cannot be read", "{what}");
        assert!(measure(&answer, "urgent-alerts").is_none(), "{what}");
        assert!(
            measure(&answer, "oldest-update-seconds").is_some(),
            "{what}"
        );
    }
}

/// A fake whose pull requests are `total` of Renovate's, in pages of the size asked (at most `cap`) by `page`, with a
/// `Link` when `has_link`.
fn pulls_in_pages(total: usize, has_link: bool, cap: usize) -> impl Fn(&str) -> Response + Clone {
    move |target: &str| {
        if !target.contains("/pulls") {
            return ok(json!([]));
        }
        let page: usize = query_of(target, "page").unwrap().parse().unwrap();
        let size: usize = query_of(target, "per_page")
            .unwrap()
            .parse::<usize>()
            .unwrap()
            .min(cap);
        let before = (page - 1) * size;
        let here = total.saturating_sub(before).min(size);
        let response = ok(json!(vec![
            pull("renovate[bot]", "2026-12-07T00:00:00Z");
            here
        ]));
        if has_link && before + here < total {
            return with_next(
                response,
                format!("<https://api.github.com/x?page={}>; rel=\"next\"", page + 1),
            );
        }
        response
    }
}

#[tokio::test]
async fn the_pull_requests_are_read_page_by_page_with_or_without_a_link() {
    for has_link in [true, false] {
        let (port, seen) = host(pulls_in_pages(25, has_link, usize::MAX)).await;
        let answer = read(&plugin(port), &["acme/app"]).await;
        let (rows, _) = table(&answer);
        assert_eq!(rows[0][5], "25, oldest 1 d", "link {has_link}");
        let pulls = seen
            .targets()
            .into_iter()
            .filter(|one| one.contains("/pulls"))
            .collect::<Vec<_>>();
        let third = "/repos/acme/app/pulls?state=open&per_page=10&page=3";
        assert!(
            pulls.contains(&third.to_owned()),
            "link {has_link}: {pulls:?}"
        );
    }
}

#[tokio::test]
async fn pull_requests_beyond_the_pages_it_reads_are_not_read_short() {
    let (port, seen) = host(pulls_in_pages(10 * 21, true, usize::MAX)).await;
    let answer = read(&plugin(port), &["acme/app"]).await;
    let (rows, _) = table(&answer);
    assert_eq!(rows[0][5], "cannot be read");
    assert_eq!(
        seen.targets()
            .iter()
            .filter(|one| one.contains("/pulls"))
            .count(),
        20
    );
}

#[tokio::test]
async fn a_host_that_gives_pull_request_pages_shorter_than_asked_is_read_to_the_end_by_its_links() {
    let (port, _) = host(pulls_in_pages(12, true, 5)).await;
    let answer = read(&plugin(port), &["acme/app"]).await;
    let (rows, _) = table(&answer);
    assert_eq!(rows[0][5], "12, oldest 1 d");
}

#[tokio::test]
async fn a_later_page_of_pull_requests_that_fails_or_is_over_the_bound_leaves_the_updates_not_read()
{
    let over_the_bound = " ".repeat(256 * 1024 + 1);
    let later = [
        ("over 256 KiB", StatusCode::OK, over_the_bound),
        (
            "a failure",
            StatusCode::INTERNAL_SERVER_ERROR,
            "[]".to_owned(),
        ),
        ("not a list", StatusCode::OK, "{}".to_owned()),
    ];
    for (what, code, text) in later {
        let (port, _) = host(move |target: &str| {
            if !target.contains("/pulls") {
                return ok(json!([alert("low")]));
            }
            if query_of(target, "page") == Some("1") {
                let page = ok(json!(vec![
                    pull("renovate[bot]", "2026-12-07T00:00:00Z");
                    10
                ]));
                return with_next(
                    page,
                    "<https://api.github.com/x?page=2>; rel=\"next\"".to_owned(),
                );
            }
            (code, text.clone()).into_response()
        })
        .await;
        let answer = read(&plugin(port), &["acme/app"]).await;
        let (rows, _) = table(&answer);
        assert_eq!(rows[0][5], "cannot be read", "{what}");
        assert!(
            measure(&answer, "oldest-update-seconds").is_none(),
            "{what}"
        );
        assert!(measure(&answer, "urgent-alerts").is_some(), "{what}");
    }
}
