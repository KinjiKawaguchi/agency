//! The address an invited person signs in with is kept in a claim record only while the claim is open: from the link
//! until it is confirmed, refused, replaced or ends. Once the claim is confirmed the address is the hosted member's
//! sign-in record's alone, and when a link expires, or a redemption ends unconfirmed, the node's own pass takes it out of
//! the record. Each test names the point after which no record of `claims/` may hold it, and the ones that hold the
//! other side of each (an open claim keeps it and still works) sit beside them.
mod common;

use agency_core::claims;
use agency_core::guests;
use agency_core::seats;
use agency_proto::claim::{ClaimInput, ClaimProgress};
use agency_proto::clock::Duration;
use agency_proto::seat::Seat;
use agency_proto::AccountKey;
use common::{alice, id, Running};

const CAROL: &str = "carol@example.com";
const DAN: &str = "dan@example.com";

fn phone() -> AccountKey {
    AccountKey::from_seed([0x71; 32])
}

async fn with_a_link() -> (Running, String) {
    let (alice, _) = alice().await;
    seats::add_seat(
        &alice.node,
        &id("acme"),
        Seat::new(id("carol"), "Carol (finance)").with_relays(vec![id("alice")]),
    )
    .unwrap();
    let link = claims::seat_invite(&alice.node, &id("acme"), id("carol"), CAROL).unwrap();
    let code = link.link.split("code=").nth(1).unwrap().to_owned();
    (alice, code)
}

fn records_with_the_address(alice: &Running) -> usize {
    alice
        .node
        .store()
        .claims()
        .unwrap()
        .iter()
        .filter(|(_, record)| record.email == CAROL)
        .count()
}

async fn redeem(alice: &Running, code: &str) {
    claims::redeem(
        &alice.node,
        &ClaimInput::signed(code, &phone(), "Firefox"),
        CAROL,
    )
    .await
    .unwrap();
}

async fn confirm(alice: &Running) {
    claims::confirm(
        &alice.node,
        &id("acme"),
        &id("carol"),
        &phone().public().pairing_code(),
    )
    .await
    .unwrap();
}

fn past_the_end(alice: &Running) {
    alice
        .clock
        .advance(Duration::days(claims::CLAIM_DAYS) + Duration::seconds(1));
}

#[tokio::test]
async fn a_confirmed_claim_keeps_no_address() {
    let (alice, code) = with_a_link().await;
    redeem(&alice, &code).await;
    confirm(&alice).await;
    assert_eq!(
        records_with_the_address(&alice),
        0,
        "the address is the sign-in record's from the confirmation"
    );
    // Nothing the node does afterwards brings it back, and the person is still signed in by it.
    claims::mark_hosted_claims(&alice.node).await.unwrap();
    claims::mark_hosted_claims(&alice.node).await.unwrap();
    assert_eq!(records_with_the_address(&alice), 0);
    assert_eq!(
        claims::state(&alice.node, CAROL).unwrap().state,
        ClaimProgress::In
    );
    assert!(
        guests::admit(&alice.node, CAROL).unwrap().is_some(),
        "the member's sign-in record keeps the address"
    );
}

#[tokio::test]
async fn an_expired_link_keeps_no_address_after_the_nodes_own_pass() {
    let (alice, _) = with_a_link().await;
    past_the_end(&alice);
    assert!(!claims::is_claimant(&alice.node, CAROL).unwrap());
    claims::mark_hosted_claims(&alice.node).await.unwrap();
    assert_eq!(records_with_the_address(&alice), 0);
}

#[tokio::test]
async fn a_redeemed_claim_that_ended_keeps_no_address_after_the_nodes_own_pass() {
    let (alice, code) = with_a_link().await;
    redeem(&alice, &code).await;
    past_the_end(&alice);
    assert!(claims::pending(&alice.node).unwrap().is_empty());
    claims::mark_hosted_claims(&alice.node).await.unwrap();
    assert_eq!(records_with_the_address(&alice), 0);
}

#[tokio::test]
async fn an_open_claim_keeps_its_address_through_the_pass_and_still_works() {
    let (alice, code) = with_a_link().await;
    claims::mark_hosted_claims(&alice.node).await.unwrap();
    assert_eq!(
        records_with_the_address(&alice),
        1,
        "an open link keeps the address"
    );
    assert!(claims::is_claimant(&alice.node, CAROL).unwrap());
    redeem(&alice, &code).await;
    claims::mark_hosted_claims(&alice.node).await.unwrap();
    assert_eq!(
        records_with_the_address(&alice),
        1,
        "a redemption that waits keeps the address"
    );
    assert!(claims::is_claimant(&alice.node, CAROL).unwrap());
    assert_eq!(claims::pending(&alice.node).unwrap().len(), 1);
    assert_eq!(
        claims::state(&alice.node, CAROL).unwrap().state,
        ClaimProgress::Waiting
    );
}

#[tokio::test]
async fn a_claim_whose_record_still_holds_the_address_loses_it_at_the_pass() {
    // What a node wrote before the address was kept only while a claim is open: a confirmed record with the address.
    let (alice, code) = with_a_link().await;
    redeem(&alice, &code).await;
    confirm(&alice).await;
    for (digest, mut record) in alice.node.store().claims().unwrap() {
        record.email = CAROL.into();
        alice.node.store().save_claim(&digest, &record).unwrap();
    }
    assert_eq!(records_with_the_address(&alice), 1);
    claims::mark_hosted_claims(&alice.node).await.unwrap();
    assert_eq!(records_with_the_address(&alice), 0);
    assert_eq!(
        claims::state(&alice.node, CAROL).unwrap().state,
        ClaimProgress::In
    );
}

#[tokio::test]
async fn each_person_is_told_of_their_own_seat_only() {
    let (alice, carol_code) = with_a_link().await;
    seats::add_seat(
        &alice.node,
        &id("acme"),
        Seat::new(id("dan"), "Dan (ops)").with_relays(vec![id("alice")]),
    )
    .unwrap();
    let dan_link = claims::seat_invite(&alice.node, &id("acme"), id("dan"), DAN).unwrap();
    let dan_code = dan_link.link.split("code=").nth(1).unwrap().to_owned();
    redeem(&alice, &carol_code).await;
    // Dan's link is open and nothing of his is redeemed: nothing of Carol's is his.
    assert!(claims::state(&alice.node, DAN).is_err());
    claims::redeem(
        &alice.node,
        &ClaimInput::signed(&dan_code, &AccountKey::from_seed([0x72; 32]), "Safari"),
        DAN,
    )
    .await
    .unwrap();
    confirm(&alice).await;
    // Carol is in; Dan waits. Each is told of their own seat, whichever of them the record of the other is next to.
    let carol = claims::state(&alice.node, CAROL).unwrap();
    assert_eq!(
        (carol.state, carol.seat.as_str()),
        (ClaimProgress::In, "Carol (finance)")
    );
    let dan = claims::state(&alice.node, DAN).unwrap();
    assert_eq!(
        (dan.state, dan.seat.as_str()),
        (ClaimProgress::Waiting, "Dan (ops)")
    );
    claims::confirm(
        &alice.node,
        &id("acme"),
        &id("dan"),
        &AccountKey::from_seed([0x72; 32]).public().pairing_code(),
    )
    .await
    .unwrap();
    let carol = claims::state(&alice.node, CAROL).unwrap();
    let dan = claims::state(&alice.node, DAN).unwrap();
    assert_eq!(
        (carol.seat.as_str(), dan.seat.as_str()),
        ("Carol (finance)", "Dan (ops)")
    );
    assert_eq!(
        alice
            .node
            .store()
            .claims()
            .unwrap()
            .iter()
            .filter(|(_, r)| !r.email.is_empty())
            .count(),
        0
    );
}
