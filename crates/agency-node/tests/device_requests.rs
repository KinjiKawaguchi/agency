//! A device asking again: a request for a key that already waits in the same scope keeps the lower of the two
//! custodies and the first request's via; another key, another scope or an expired request keeps nothing of it.
mod common;

use agency_core::devices::{guest_requests, pending_requests, request_device_as};
use agency_core::guests::{Caller, Guest};
use agency_core::Node;
use agency_proto::client::{DeviceRequest, DeviceRequestInput, GuestRef, RequestVia};
use agency_proto::Custody::{self, Browser, File, Hardware};
use agency_proto::{AccountKey, PublicKey};
use common::{alice, id};

fn ask(
    node: &Node,
    caller: &Caller,
    key: &PublicKey,
    custody: Option<Custody>,
    via: RequestVia,
) -> DeviceRequest {
    let input = DeviceRequestInput {
        label: "Laptop".into(),
        public_key: key.clone(),
        custody,
    };
    request_device_as(node, caller, input, Some(via), None).unwrap()
}

fn through(email: &str) -> RequestVia {
    RequestVia::Access {
        email: email.into(),
    }
}

fn waiting_for(requests: Vec<DeviceRequest>, key: &PublicKey) -> DeviceRequest {
    let mut listed: Vec<_> = requests
        .into_iter()
        .filter(|one| &one.public_key == key)
        .collect();
    assert_eq!(
        listed.len(),
        1,
        "one waiting request for the key: {listed:?}"
    );
    listed.remove(0)
}

#[tokio::test]
async fn a_repeated_request_keeps_the_lower_custody_whatever_the_order() {
    let (alice, _) = alice().await;
    let pairs = [
        (Some(File), Some(Hardware), Some(File)),
        (Some(Browser), Some(Hardware), Some(Browser)),
        (Some(File), Some(Browser), Some(File)),
        (None, Some(Hardware), None),
        (None, Some(File), None),
    ];
    for (one, other, kept) in pairs {
        for (first, second) in [(one, other), (other, one)] {
            let key = AccountKey::generate().public();
            ask(
                &alice.node,
                &Caller::Owner,
                &key,
                first,
                through("alice@example.com"),
            );
            let again = ask(&alice.node, &Caller::Owner, &key, second, RequestVia::Local);
            let case = format!("{first:?} then {second:?}");
            assert_eq!(again.custody, kept, "the answer, {case}");
            assert_eq!(again.via, Some(through("alice@example.com")), "{case}");
            let stored = waiting_for(pending_requests(&alice.node).unwrap(), &key);
            assert_eq!(stored.custody, kept, "the waiting request, {case}");
            assert_eq!(stored.via, Some(through("alice@example.com")), "{case}");
        }
    }
}

#[tokio::test]
async fn another_key_answers_with_its_own_custody_and_via() {
    let (alice, _) = alice().await;
    let (first, second) = (
        AccountKey::generate().public(),
        AccountKey::generate().public(),
    );
    ask(
        &alice.node,
        &Caller::Owner,
        &first,
        Some(File),
        through("alice@example.com"),
    );
    let other = ask(
        &alice.node,
        &Caller::Owner,
        &second,
        Some(Hardware),
        RequestVia::Local,
    );
    assert_eq!(other.custody, Some(Hardware));
    assert_eq!(other.via, Some(RequestVia::Local));
}

#[tokio::test]
async fn a_guest_asking_for_a_key_the_owner_waits_with_keeps_its_own_custody_and_via() {
    let (alice, _) = alice().await;
    let key = AccountKey::generate().public();
    ask(
        &alice.node,
        &Caller::Owner,
        &key,
        Some(File),
        through("alice@example.com"),
    );
    let guest = Caller::Guest(Guest::new("bob@example.com", id("acme"), id("bob")));
    let answer = ask(
        &alice.node,
        &guest,
        &key,
        Some(Hardware),
        through("bob@example.com"),
    );
    assert_eq!(answer.custody, Some(Hardware));
    assert_eq!(
        answer.via,
        Some(through("bob@example.com")),
        "the owner's via never reaches the guest"
    );
    let scope = GuestRef {
        member: id("bob"),
        org: id("acme"),
    };
    let stored = waiting_for(guest_requests(&alice.node, &scope).unwrap(), &key);
    assert_eq!(stored.custody, Some(Hardware));
    assert_eq!(stored.via, Some(through("bob@example.com")));
    let owners = waiting_for(pending_requests(&alice.node).unwrap(), &key);
    assert_eq!(
        owners.custody,
        Some(File),
        "the owner's request is left as it was"
    );
    assert_eq!(owners.via, Some(through("alice@example.com")));
}

#[tokio::test]
async fn a_request_after_the_first_expired_takes_its_own_custody_and_via() {
    let (alice, _) = alice().await;
    let key = AccountKey::generate().public();
    ask(
        &alice.node,
        &Caller::Owner,
        &key,
        Some(File),
        through("alice@example.com"),
    );
    alice.clock.advance(agency_proto::clock::Duration::seconds(
        agency_core::devices::REQUEST_SECONDS + 1,
    ));
    let fresh = ask(
        &alice.node,
        &Caller::Owner,
        &key,
        Some(Hardware),
        RequestVia::Local,
    );
    assert_eq!(fresh.custody, Some(Hardware));
    assert_eq!(fresh.via, Some(RequestVia::Local));
}
