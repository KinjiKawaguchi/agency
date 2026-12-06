//! A claim link that was redeemed and is never confirmed ends: seven days after it was redeemed, the same lifetime as a
//! link that was not redeemed, the address is nobody again, the owner is no longer asked to confirm it, and its device
//! key is free for another claim. Each test holds both sides of the end: the last second before it and the end itself.
mod common;

use agency_core::claims;
use agency_core::seats;
use agency_core::ErrorKind;
use agency_proto::clock::Duration;
use agency_proto::seat::Seat;
use agency_proto::AccountKey;
use agency_proto::{Custody, Device, Timestamp};
use common::access::{access_token, behind_access_with_runtime, PUBLIC_HOST};
use common::{id, Running};

const CAROL: &str = "carol@example.com";
const DAN: &str = "dan@example.com";
const ERIN: &str = "erin@example.com";

fn seat(raw: &str, label: &str) -> Seat {
    Seat::new(id(raw), label).with_relays(vec![id("alice")])
}

fn key(seed: u8) -> AccountKey {
    AccountKey::from_seed([seed; 32])
}

/// Alice's org behind Access, with the seats `carol` and `dan` and a link for each; the codes of the links.
async fn with_two_links() -> (Running, String, String) {
    let (alice, _) = behind_access_with_runtime(Some("ABCDE12345.dev.example.agency")).await;
    let code = |link: claims::SeatInvite| link.link.split("code=").nth(1).unwrap().to_owned();
    seats::add_seat(&alice.node, &id("acme"), seat("carol", "Carol (finance)")).unwrap();
    seats::add_seat(&alice.node, &id("acme"), seat("dan", "Dan (legal)")).unwrap();
    let carol = claims::seat_invite(&alice.node, &id("acme"), id("carol"), CAROL).unwrap();
    let dan = claims::seat_invite(&alice.node, &id("acme"), id("dan"), DAN).unwrap();
    (alice, code(carol), code(dan))
}

async fn redeem(
    alice: &Running,
    code: &str,
    email: &str,
    key: &AccountKey,
) -> agency_core::Result<()> {
    claims::redeem(
        &alice.node,
        code,
        email,
        &key.public().encoded(),
        "Firefox on Windows",
    )
    .await
    .map(|_| ())
}

/// The status the claim route answers to `email`'s sign-in, made `later` after the time the tokens of the tests are made for.
async fn asks_where_it_stands(alice: &Running, email: &str, later: Duration) -> u16 {
    let shift = later.whole_seconds();
    reqwest::Client::new()
        .get(format!("{}/api/claim", alice.url()))
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1")
        .header(
            "cf-access-jwt-assertion",
            access_token(email, |claims| {
                claims["exp"] = (claims["exp"].as_i64().unwrap() + shift).into();
                claims["nbf"] = (claims["nbf"].as_i64().unwrap() + shift).into();
            }),
        )
        .send()
        .await
        .unwrap()
        .status()
        .as_u16()
}

/// How long after the links were made it is, one second before Carol's claim ends: she redeemed one day in.
fn one_second_before_the_end() -> Duration {
    Duration::days(1) + Duration::days(claims::CLAIM_DAYS) - Duration::seconds(1)
}

/// Carol redeems one day after her link was made, then time runs to one second before her claim ends.
async fn redeemed_and_almost_over() -> (Running, String) {
    let (alice, carol, dan) = with_two_links().await;
    alice.clock.advance(Duration::days(1));
    redeem(&alice, &carol, CAROL, &key(0x71)).await.unwrap();
    alice
        .clock
        .advance(Duration::days(claims::CLAIM_DAYS) - Duration::seconds(1));
    (alice, dan)
}

#[tokio::test]
async fn an_address_that_redeemed_is_a_claimant_until_seven_days_after_it_redeemed_and_nobody_after(
) {
    let (alice, _) = redeemed_and_almost_over().await;
    // Eight days after the link was made, six days and 23:59:59 after it was redeemed: the link's own seven days are
    // over, and the claim is not.
    assert!(claims::is_claimant(&alice.node, CAROL));
    assert_eq!(
        asks_where_it_stands(&alice, CAROL, one_second_before_the_end()).await,
        200
    );

    alice.clock.advance(Duration::seconds(1));
    assert!(
        !claims::is_claimant(&alice.node, CAROL),
        "the end itself is the end"
    );
    assert_eq!(
        asks_where_it_stands(
            &alice,
            CAROL,
            one_second_before_the_end() + Duration::seconds(1)
        )
        .await,
        403,
        "the address is nobody again"
    );
}

#[tokio::test]
async fn the_owner_is_asked_to_confirm_a_claim_only_while_it_lasts() {
    let (alice, _) = redeemed_and_almost_over().await;
    assert_eq!(claims::pending(&alice.node).len(), 1);

    alice.clock.advance(Duration::seconds(1));
    assert!(
        claims::pending(&alice.node).is_empty(),
        "an ended claim is not listed"
    );
    let pairing = key(0x71).public().pairing_code();
    let error = claims::confirm(&alice.node, &id("acme"), &id("carol"), &pairing)
        .await
        .unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::NotFound,
        "an ended claim cannot be confirmed: {error:?}"
    );
}

#[tokio::test]
async fn an_ended_claim_frees_its_key_for_another_claim() {
    let (alice, dan) = redeemed_and_almost_over().await;
    // Dan's own link is as old as Carol's and so ended long since; make him a fresh one, as the owner would.
    let fresh = claims::seat_invite(&alice.node, &id("acme"), id("dan"), DAN).unwrap();
    let fresh = fresh.link.split("code=").nth(1).unwrap().to_owned();
    assert_ne!(fresh, dan);
    let error = redeem(&alice, &fresh, DAN, &key(0x71)).await.unwrap_err();
    assert_eq!(
        error.kind,
        ErrorKind::Conflict,
        "while Carol's claim lasts it holds the key: {error:?}"
    );

    alice.clock.advance(Duration::seconds(1));
    redeem(&alice, &fresh, DAN, &key(0x71)).await.unwrap();
}

#[tokio::test]
async fn a_claim_whose_redeem_time_cannot_be_read_has_ended() {
    // An address with no other link, so that only this record decides.
    let (alice, _, _) = with_two_links().await;
    let redemption = claims::Redemption {
        public_key: key(0x71).public(),
        label: "Firefox on Windows".to_owned(),
        redeemed_at: "not a time".to_owned(),
    };
    let record = claims::ClaimRecord {
        org: id("acme"),
        seat: id("carol"),
        email: ERIN.to_owned(),
        expires_at: alice.node.now_text(),
        state: claims::ClaimState::Redeemed(redemption),
    };
    alice
        .node
        .store()
        .save_claim("unreadable", &record)
        .unwrap();

    assert!(!claims::is_claimant(&alice.node, ERIN));
    assert!(claims::pending(&alice.node).is_empty());
}

#[tokio::test]
async fn a_claim_whose_end_falls_between_the_publish_and_the_mark_is_still_marked_confirmed() {
    let (alice, _) = redeemed_and_almost_over().await;
    // The signing checked the claim (it lasted) and published the member's version; the end falls before the mark.
    alice.clock.advance(Duration::seconds(1));
    assert!(
        !claims::is_claimant(&alice.node, CAROL),
        "the claim has ended"
    );

    claims::mark_confirmed(&alice.node, &id("acme"), &id("carol"), &key(0x71).public()).unwrap();

    let (_, record) = alice
        .node
        .store()
        .claims()
        .into_iter()
        .find(|(_, record)| record.email == CAROL)
        .expect("carol's claim");
    assert!(
        matches!(record.state, claims::ClaimState::Confirmed(_)),
        "{record:?}"
    );
}

#[tokio::test]
async fn an_ended_claim_is_not_told_as_waiting() {
    let (alice, carol_code, _) = with_two_links().await;
    alice.clock.advance(Duration::days(1));
    redeem(&alice, &carol_code, CAROL, &key(0x41))
        .await
        .unwrap();
    alice.clock.advance(Duration::days(claims::CLAIM_DAYS));
    seats::add_seat(&alice.node, &id("acme"), seat("frank", "Frank (ops)")).unwrap();
    claims::seat_invite(&alice.node, &id("acme"), id("frank"), CAROL).unwrap();
    assert!(
        claims::is_claimant(&alice.node, CAROL),
        "the new link makes her a claimant"
    );

    let told = claims::state(&alice.node, CAROL);
    assert!(
        told.is_err(),
        "the ended claim is told as {:?}",
        told.map(|one| one.state)
    );
}

/// What a signing run does before the mark: the seat becomes a member of the version with `key` as its device.
fn host_as_the_signing_does(alice: &Running, seat: &str, email: &str, key: &AccountKey) {
    let public = key.public();
    let device = Device::new(
        public.device_id(),
        "Firefox on Windows".to_owned(),
        public.clone(),
        Timestamp::parse(&alice.node.now_text()).unwrap(),
    )
    .with_custody(Custody::Browser);
    // A signing run hosts the seat and leaves its claim as it was until it marks it. `host_seat` is the owner's own
    // command and ends the links of the seat, so the claims are put back as the run leaves them.
    let kept = alice.node.store().claims();
    seats::host_seat(&alice.node, &id("acme"), &id(seat), device, email).unwrap();
    for (digest, record) in kept {
        alice.node.store().save_claim(&digest, &record).unwrap();
        alice.node.store().save_claim_for_seat(&record.org, &record.seat, &digest).unwrap();
    }
}

fn state_of_carols_claim(alice: &Running) -> claims::ClaimState {
    alice
        .node
        .store()
        .claims()
        .into_iter()
        .find(|(_, record)| record.email == CAROL)
        .expect("carol's claim")
        .1
        .state
}

#[tokio::test]
async fn confirm_marks_the_claim_of_a_member_a_stopped_signing_made_after_the_claim_ended() {
    let (alice, _) = redeemed_and_almost_over().await;
    // The signing published the member's version and the node stopped before the mark; the end falls meanwhile.
    host_as_the_signing_does(&alice, "carol", CAROL, &key(0x71));
    alice.clock.advance(Duration::seconds(1));
    assert!(
        !claims::is_claimant(&alice.node, CAROL),
        "the claim has ended"
    );

    claims::confirm(
        &alice.node,
        &id("acme"),
        &id("carol"),
        &key(0x71).public().pairing_code(),
    )
    .await
    .expect("the member's claim is marked, whatever its end");

    assert!(
        matches!(
            state_of_carols_claim(&alice),
            claims::ClaimState::Confirmed(_)
        ),
        "{:?}",
        state_of_carols_claim(&alice)
    );
}

#[tokio::test]
async fn confirm_refuses_an_ended_claim_when_the_member_has_another_key() {
    let (alice, _) = redeemed_and_almost_over().await;
    host_as_the_signing_does(&alice, "carol", CAROL, &key(0x72));
    alice.clock.advance(Duration::seconds(1));

    let refused = claims::confirm(
        &alice.node,
        &id("acme"),
        &id("carol"),
        &key(0x71).public().pairing_code(),
    )
    .await
    .expect_err("an ended claim whose key is not the member's is not confirmed");

    assert_eq!(refused.kind, ErrorKind::NotFound);
    assert!(
        matches!(
            state_of_carols_claim(&alice),
            claims::ClaimState::Redeemed(_)
        ),
        "{:?}",
        state_of_carols_claim(&alice)
    );
}

fn carols_seat_in_the_org() -> (agency_proto::Id, agency_proto::Id) {
    (id("acme"), id("carol"))
}

/// The state the stopped signing leaves: Carol's member is hosted with her key, her claim is not marked, and its end
/// has passed.
async fn stopped_after_the_publish_and_ended() -> Running {
    let (alice, _) = redeemed_and_almost_over().await;
    host_as_the_signing_does(&alice, "carol", CAROL, &key(0x71));
    alice.clock.advance(Duration::seconds(1));
    assert!(
        !claims::is_claimant(&alice.node, CAROL),
        "the claim has ended"
    );
    alice
}

#[tokio::test]
async fn the_node_marks_the_claim_a_stopped_signing_left_without_the_owner_confirming_again() {
    let alice = stopped_after_the_publish_and_ended().await;

    let marked = claims::mark_hosted_claims(&alice.node).await.unwrap();

    assert_eq!(marked, vec![carols_seat_in_the_org()]);
    assert!(
        matches!(
            state_of_carols_claim(&alice),
            claims::ClaimState::Confirmed(_)
        ),
        "{:?}",
        state_of_carols_claim(&alice)
    );
    assert!(
        claims::mark_hosted_claims(&alice.node)
            .await
            .unwrap()
            .is_empty(),
        "a marked claim is left alone"
    );
}

#[tokio::test]
async fn the_owners_client_cannot_confirm_that_claim_again_so_the_node_marks_it() {
    let alice = stopped_after_the_publish_and_ended().await;
    alice.root_keys.ask_presence(true);

    // The race is in a held signing: the client's confirm is held for the root key's presence, and it finds a claim
    // only while it waits.
    let refused = claims::confirm_from_client(
        &alice.node,
        &id("acme"),
        &id("carol"),
        &key(0x71).public().pairing_code(),
    )
    .await
    .expect_err("the client cannot confirm a claim that ended");
    assert_eq!(refused.kind, ErrorKind::NotFound);

    claims::mark_hosted_claims(&alice.node).await.unwrap();

    assert!(
        matches!(
            state_of_carols_claim(&alice),
            claims::ClaimState::Confirmed(_)
        ),
        "{:?}",
        state_of_carols_claim(&alice)
    );
}

#[tokio::test]
async fn the_node_leaves_a_claim_alone_when_the_member_has_another_key() {
    let (alice, _) = redeemed_and_almost_over().await;
    host_as_the_signing_does(&alice, "carol", CAROL, &key(0x72));
    alice.clock.advance(Duration::seconds(1));

    let marked = claims::mark_hosted_claims(&alice.node).await.unwrap();

    assert!(marked.is_empty(), "{marked:?}");
    assert!(
        matches!(
            state_of_carols_claim(&alice),
            claims::ClaimState::Redeemed(_)
        ),
        "{:?}",
        state_of_carols_claim(&alice)
    );
}

#[tokio::test]
async fn the_node_leaves_a_claim_alone_when_its_seat_has_no_member_yet() {
    let (alice, _) = redeemed_and_almost_over().await;

    let marked = claims::mark_hosted_claims(&alice.node).await.unwrap();

    assert!(marked.is_empty(), "{marked:?}");
    assert_eq!(
        claims::pending(&alice.node).len(),
        1,
        "the claim still waits for the owner"
    );
}

/// A member that has the claim's key as a device but that this node does not host.
async fn carol_not_hosted_here() -> Running {
    let alice = stopped_after_the_publish_and_ended().await;
    agency_core::orgs::amend(&alice.node, &id("acme"), |body| {
        for person in body.people.iter_mut() {
            // A member with a node of its own, and the browser's key among its devices.
            person.hosted_by = None;
            person.public_key = Some(key(0x90).public());
        }
        Ok(())
    })
    .unwrap();
    alice
}

#[tokio::test]
async fn confirm_leaves_the_claim_of_a_member_this_node_does_not_host_alone() {
    let alice = carol_not_hosted_here().await;

    let refused = claims::confirm(
        &alice.node,
        &id("acme"),
        &id("carol"),
        &key(0x71).public().pairing_code(),
    )
    .await
    .expect_err("an ended claim is not confirmed by a member this node does not host");

    assert_eq!(refused.kind, ErrorKind::NotFound);
    assert!(
        matches!(
            state_of_carols_claim(&alice),
            claims::ClaimState::Redeemed(_)
        ),
        "{:?}",
        state_of_carols_claim(&alice)
    );
}

#[tokio::test]
async fn the_node_leaves_the_claim_of_a_member_it_does_not_host_alone() {
    let alice = carol_not_hosted_here().await;

    let marked = claims::mark_hosted_claims(&alice.node).await.unwrap();

    assert!(marked.is_empty(), "{marked:?}");
}

#[tokio::test]
async fn a_node_that_starts_after_a_stopped_signing_marks_the_claim_by_itself() {
    let alice = stopped_after_the_publish_and_ended().await;

    agency_node::background::start(
        alice.node.clone(),
        alice.logger(),
        agency_node::background::Schedule::default(),
    );

    for _ in 0..100 {
        if matches!(
            state_of_carols_claim(&alice),
            claims::ClaimState::Confirmed(_)
        ) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!(
        "the node's own pass left the claim {:?}",
        state_of_carols_claim(&alice)
    );
}

#[tokio::test]
async fn a_run_whose_claim_the_node_marked_first_is_done_not_failed() {
    let alice = stopped_after_the_publish_and_ended().await;
    // A pass of the node marked the claim between the run's publish and its mark.
    claims::mark_hosted_claims(&alice.node).await.unwrap();

    claims::mark_confirmed(&alice.node, &id("acme"), &id("carol"), &key(0x71).public())
        .expect("the claim is marked with that key: the run's version is out, and it has nothing left to do");

    assert!(
        matches!(
            state_of_carols_claim(&alice),
            claims::ClaimState::Confirmed(_)
        ),
        "{:?}",
        state_of_carols_claim(&alice)
    );
}

#[tokio::test]
async fn a_mark_for_another_key_finds_no_claim_even_when_the_seat_is_confirmed() {
    let alice = stopped_after_the_publish_and_ended().await;
    claims::mark_hosted_claims(&alice.node).await.unwrap();

    let refused =
        claims::mark_confirmed(&alice.node, &id("acme"), &id("carol"), &key(0x72).public())
            .expect_err("a claim confirmed with another key is not this run's");

    assert_eq!(refused.kind, ErrorKind::BadRequest);
}
