//! A route served in two Client API versions (agency#1092): an app that says nothing gets N-1, as one released
//! before N does; an app that says it speaks N gets N; and a header that does not read is refused on every route.
//! The route is the test-only one of `test-routes`, so that the first real break of the Client API is only the break.
mod common;

use common::{alice, body, get, Running};
use reqwest::StatusCode;
use serde_json::{json, Value};

const VERSIONED: &str = "/api/test/versioned";

async fn read(alice: &Running, path: &str, speaks: Option<&str>) -> (StatusCode, Value) {
    let mut request = get(alice, path);
    if let Some(version) = speaks {
        request = request.header("x-agency-client-api", version);
    }
    body(request.send().await.unwrap()).await
}

#[tokio::test]
async fn an_app_that_says_nothing_reads_the_older_version_and_one_that_speaks_the_newer_reads_it() {
    let (alice, _) = alice().await;
    assert_eq!(
        read(&alice, VERSIONED, None).await,
        (StatusCode::OK, json!({ "name": "acme" }))
    );
    assert_eq!(
        read(&alice, VERSIONED, Some("1")).await,
        (StatusCode::OK, json!({ "name": "acme" }))
    );
    assert_eq!(
        read(&alice, VERSIONED, Some("2")).await,
        (StatusCode::OK, json!({ "label": "acme" }))
    );
    assert_eq!(
        read(&alice, VERSIONED, Some("3")).await,
        (StatusCode::OK, json!({ "label": "acme" })),
        "an app ahead of the node reads the newest it serves"
    );
}

#[tokio::test]
async fn a_header_that_does_not_read_is_refused_and_a_route_that_never_changed_ignores_a_good_one()
{
    let (alice, _) = alice().await;
    let (status, said) = read(&alice, "/api/me", Some("two")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .contains("x-agency-client-api"),
        "{said}"
    );
    let (plain, _) = read(&alice, "/api/me", None).await;
    let (speaking, _) = read(&alice, "/api/me", Some("2")).await;
    assert_eq!((plain, speaking), (StatusCode::OK, StatusCode::OK));
}
