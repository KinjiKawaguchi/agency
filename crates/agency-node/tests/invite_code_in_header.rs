//! The root's node reads the invite code of a definition read from the `x-agency-invite-code` header, and from the
//! query string only until `INVITE_CODE_IN_QUERY_UNTIL` (agency#2980): a link that an older joiner holds still works for
//! the release it was made in, and nothing keeps a URL with a code once that day has passed. A join that fails says
//! nothing of the URL it went to.
mod common;

use agency_adapters::peers::INVITE_CODE;
use agency_core::invites::{invite, join};
use agency_core::orgs::INVITE_CODE_IN_QUERY_UNTIL;
use agency_proto::clock::{self, Duration};
use agency_proto::invite::Invite;
use agency_proto::{Id, Role};
use common::{alice, id, memory_runtime, node, Running};
use reqwest::{Client, StatusCode};

fn acme() -> Id {
    id("acme")
}

fn code_of(link: &str) -> String {
    Invite::parse(link).unwrap().code
}

/// The status of a read of acme's definition that carries no signature, with the code where the test puts it.
async fn read(alice: &Running, header: Option<&str>, query: Option<&str>) -> StatusCode {
    let mut request = Client::new().get(format!("{}/fed/v1/orgs/acme/definition", alice.url()));
    if let Some(code) = header {
        request = request.header(INVITE_CODE, code);
    }
    if let Some(code) = query {
        request = request.query(&[("code", code)]);
    }
    request.send().await.unwrap().status()
}

#[tokio::test]
async fn the_header_carries_the_code_and_the_query_does_while_its_day_has_not_passed() {
    let (alice, _) = alice().await;
    let code = code_of(&invite(&alice.node, &acme(), None, Role::Member).unwrap());
    assert_eq!(read(&alice, Some(&code), None).await, StatusCode::OK);
    assert_eq!(read(&alice, None, Some(&code)).await, StatusCode::OK);
    assert!(
        read(&alice, None, None).await.is_client_error(),
        "no code, no signature"
    );
    assert!(read(&alice, Some("another-code"), None)
        .await
        .is_client_error());
}

#[tokio::test]
async fn the_header_is_the_code_when_both_are_given() {
    let (alice, _) = alice().await;
    let code = code_of(&invite(&alice.node, &acme(), None, Role::Member).unwrap());
    let refused = read(&alice, Some("another-code"), Some(&code)).await;
    assert!(
        refused.is_client_error(),
        "the query does not make up for a wrong header: {refused}"
    );
    assert_eq!(
        read(&alice, Some(&code), Some("another-code")).await,
        StatusCode::OK
    );
}

#[tokio::test]
async fn after_its_day_the_query_is_not_read_and_the_header_is() {
    let (alice, _) = alice().await;
    let until = clock::parse(INVITE_CODE_IN_QUERY_UNTIL).unwrap();
    let before = until - alice.node.now() - Duration::seconds(1);
    alice.clock.advance(before);
    let code = code_of(&invite(&alice.node, &acme(), None, Role::Member).unwrap());
    assert_eq!(
        read(&alice, None, Some(&code)).await,
        StatusCode::OK,
        "the last second"
    );
    alice.clock.advance(Duration::seconds(1));
    let refused = read(&alice, None, Some(&code)).await;
    assert!(refused.is_client_error(), "on the day: {refused}");
    assert_eq!(read(&alice, Some(&code), None).await, StatusCode::OK);
}

#[tokio::test]
async fn a_join_that_fails_says_nothing_of_the_url_or_the_code() {
    let (alice, _) = alice().await;
    let bob = node("bob", memory_runtime().0).await;
    let link = invite(&alice.node, &acme(), None, Role::Member).unwrap();
    let dead = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = dead.local_addr().unwrap();
    drop(dead);
    let elsewhere = Invite {
        node: format!("http://{address}"),
        ..Invite::parse(&link).unwrap()
    }
    .to_link();
    let said = join(&bob.node, &elsewhere, |_| true)
        .await
        .unwrap_err()
        .to_string();
    assert!(said.contains("did not return the org definition"), "{said}");
    for secret in [code_of(&link), "/fed/v1".into(), "code=".into()] {
        assert!(!said.contains(&secret), "{secret:?} is in {said:?}");
    }
}
