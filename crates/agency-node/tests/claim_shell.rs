//! The landing page of a claim link: `GET` and `HEAD` of exactly `/claim` answer anyone, without a sign-in and
//! without the write token, with one document that holds nothing of the node. Every other path, one that only
//! starts like it included, is admitted as before.
mod common;

use common::access::{access_token, behind_access, PUBLIC_HOST};
use common::handoff::{header, request, status};
use common::{Running, TOKEN};
use reqwest::{Client, RequestBuilder, StatusCode};

const OWNER: &str = "alice@example.com";

fn through_tunnel(running: &Running, path: &str) -> RequestBuilder {
    request(running, path)
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1")
}

fn signed_in(running: &Running, path: &str, email: &str) -> RequestBuilder {
    through_tunnel(running, path).header("cf-access-jwt-assertion", access_token(email, |_| {}))
}

/// The status, the headers that say what a browser may do with the answer, and the body.
async fn answer(builder: RequestBuilder) -> (StatusCode, Vec<(String, String)>, String) {
    let response = builder.send().await.unwrap();
    let status = response.status();
    let mut headers: Vec<(String, String)> = response
        .headers()
        .iter()
        .filter(|(name, _)| name.as_str() != "date")
        .map(|(name, value)| (name.to_string(), value.to_str().unwrap().to_owned()))
        .collect();
    headers.sort();
    (status, headers, response.text().await.unwrap())
}

fn value<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(one, _)| one == name)
        .map(|(_, value)| value.as_str())
}

#[tokio::test]
async fn the_landing_page_answers_without_a_sign_in_and_without_the_token() {
    let running = behind_access(None).await;
    let (status, headers, body) = answer(through_tunnel(&running, "/claim")).await;
    assert_eq!(status, StatusCode::OK, "no sign-in, no redirect");
    assert_eq!(
        value(&headers, "content-type"),
        Some("text/html; charset=utf-8")
    );
    assert_eq!(value(&headers, "cache-control"), Some("no-store"));
    assert_eq!(value(&headers, "referrer-policy"), Some("no-referrer"));
    assert_eq!(value(&headers, "x-content-type-options"), Some("nosniff"));
    let policy = value(&headers, "content-security-policy").unwrap();
    assert!(
        policy.starts_with("default-src 'none'; script-src 'sha256-"),
        "{policy}"
    );
    assert!(policy.contains("connect-src 'none'"), "{policy}");
    assert!(policy.contains("frame-ancestors 'none'"), "{policy}");
    assert!(value(&headers, "set-cookie").is_none(), "it sets no cookie");
    assert!(!body.contains(TOKEN), "the write token stays out of it");
    assert!(!body.contains("agency-token"));
    assert!(body.contains("<script>") && body.contains("AgencyClaimLanding"));
    assert!(
        !body.contains("/landing/"),
        "it loads no path the gateway would hold back"
    );
    assert!(body.contains("href=\"/claim/continue\""));

    let head = through_tunnel(&running, "/claim").build().unwrap();
    let head = Client::new()
        .head(head.url().clone())
        .headers(head.headers().clone())
        .send()
        .await
        .unwrap();
    assert_eq!(head.status(), StatusCode::OK);
    assert_eq!(header(head.headers(), "cache-control"), Some("no-store"));
}

#[tokio::test]
async fn the_landing_page_is_the_same_for_everyone_so_it_holds_nothing_of_the_node() {
    let running = behind_access(None).await;
    let stranger = answer(through_tunnel(&running, "/claim")).await;
    for (who, builder) in [
        ("the owner", signed_in(&running, "/claim", OWNER)),
        (
            "someone else signed in",
            signed_in(&running, "/claim", "mallory@example.com"),
        ),
        ("a direct local request", request(&running, "/claim")),
        (
            "with a query",
            through_tunnel(&running, "/claim?org=acme&code=x"),
        ),
        (
            "with the token's header",
            through_tunnel(&running, "/claim").header("x-agency-token", TOKEN),
        ),
    ] {
        let seen = answer(builder).await;
        assert_eq!(
            seen, stranger,
            "{who}: no header, cookie or body says who asked or what the node holds"
        );
    }
    let (_, headers, body) = stranger;
    for (_, header_value) in &headers {
        assert!(
            !header_value.contains(OWNER) && !header_value.contains("acme"),
            "{header_value}"
        );
    }
    for node_data in [OWNER, "acme", "r-1", TOKEN] {
        assert!(!body.contains(node_data), "{node_data}");
    }
}

#[tokio::test]
async fn every_other_path_and_method_is_as_before() {
    let running = behind_access(None).await;
    for path in [
        "/claim/",
        "/claim/continue",
        "/claim/x",
        "/claimx",
        "/claims",
        "/claim.html",
        "/Claim",
        "/CLAIM",
        "/claim%2Fcontinue",
        "/claim;x",
        "/landing/claim.js",
        "/landing/claim.css",
        "/api/claim",
        "/",
    ] {
        let unsigned = through_tunnel(&running, path);
        let refused = status(unsigned).await;
        assert!(
            refused == StatusCode::UNAUTHORIZED || refused == StatusCode::BAD_REQUEST,
            "{path}: {refused}, behind the sign-in like every other path"
        );
    }

    let (status_of_page, _, page) = answer(signed_in(&running, "/claim/continue", OWNER)).await;
    assert_eq!(status_of_page, StatusCode::OK);
    assert!(
        page.contains(TOKEN),
        "the page behind the sign-in still carries the token"
    );

    for method in ["POST", "PUT", "DELETE", "PATCH"] {
        let response = Client::new()
            .request(method.parse().unwrap(), format!("{}/claim", running.url()))
            .header("host", PUBLIC_HOST)
            .header("cf-ray", "1")
            .header("x-agency-token", TOKEN)
            .header("content-type", "application/json")
            .body("{}")
            .send()
            .await
            .unwrap();
        assert_eq!(
            response.status(),
            StatusCode::METHOD_NOT_ALLOWED,
            "{method}: only reads the page"
        );
        let body = response.text().await.unwrap();
        assert!(!body.contains(TOKEN), "{method}");
    }
}

/// Over any path a browser can send: only exactly `/claim` answers without a sign-in. A path that starts like it,
/// differs from it in case, or ends after it in any way is refused as every other path is. Bounds: paths made of a
/// prefix near `/claim` and up to 12 characters of the ones a path holds unencoded, 256 of them.
#[test]
fn over_generated_paths_only_exactly_the_claim_path_is_outside_the_sign_in() {
    use proptest::prelude::*;
    use proptest::test_runner::{Config, TestRunner};

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let running = runtime.block_on(behind_access(None));
    let paths = (
        prop::sample::select(vec![
            "/claim",
            "/Claim",
            "/clai",
            "/claim/",
            "/",
            "/landing/",
            "/api/",
        ]),
        "[a-zA-Z0-9/._;~!$&'()*+,=:@-]{0,12}",
    )
        .prop_map(|(prefix, rest)| format!("{prefix}{rest}"));
    let mut runner = TestRunner::new(Config::with_cases(256));
    runner
        .run(&paths, |path| {
            let built = through_tunnel(&running, &path).build().unwrap();
            let sent = built.url().path().to_owned();
            let answered = runtime.block_on(status(through_tunnel(&running, &path)));
            if sent == "/claim" {
                prop_assert_eq!(answered, StatusCode::OK, "{} sent as {}", path, sent);
            } else {
                prop_assert_ne!(answered, StatusCode::OK, "{} sent as {}", path, sent);
            }
            Ok(())
        })
        .unwrap();
}
