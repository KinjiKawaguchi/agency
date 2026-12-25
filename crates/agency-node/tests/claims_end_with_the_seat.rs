//! A claim link redeems the seat it was made for (agency#2976): a link ends whenever its seat leaves the definition,
//! however it leaves (removed, taken by a join with a seat invite, taken by a member, hosted directly), and a seat that
//! comes back under the same id starts with no link. A link that cannot be ended stops the change: the version is not
//! signed with a link left behind.
mod common;

use agency_core::claims::{self, ClaimRecord};
use agency_core::invites::{invite_for_seat, join, Joined};
use agency_core::members::remove_member_to_seat;
use agency_core::{orgs, pending_root, seats, ErrorKind};
use agency_proto::claim::ClaimInput;
use agency_proto::invite::code_digest;
use agency_proto::seat::Seat;
use agency_proto::{AccountKey, Device, Id, Role, Timestamp};
use common::{alice, id, memory_runtime, node, Running};
use std::os::unix::fs::PermissionsExt;

fn acme() -> Id {
    id("acme")
}

async fn with_seats() -> Running {
    let (alice, _) = alice().await;
    for (raw, label) in [("carol", "Carol"), ("dan", "Dan")] {
        let seat = Seat::new(id(raw), label).with_relays(vec![id("alice")]);
        seats::add_seat(&alice.node, &acme(), seat).unwrap();
    }
    alice
}

/// A claim link for `seat`, and the code in it.
fn link_for(alice: &Running, seat: &str, email: &str) -> String {
    let made = claims::seat_invite(&alice.node, &acme(), id(seat), email).unwrap();
    made.link.split("code=").nth(1).unwrap().to_owned()
}

fn links(alice: &Running) -> Vec<Id> {
    let mut seats: Vec<Id> = alice
        .node
        .store()
        .claims()
        .unwrap()
        .into_iter()
        .map(|(_, one)| one.seat)
        .collect();
    seats.sort();
    seats
}

/// A link of `seat` that the index of links by seat does not name: kept under the digest of `code`, which was made for
/// another seat of the org.
fn stray_link(alice: &Running, code: &str, seat: &str) {
    let digest = code_digest(code);
    let record = alice.node.store().load_claim(&digest).unwrap().unwrap();
    let strayed = ClaimRecord {
        seat: id(seat),
        ..record
    };
    alice.node.store().save_claim(&digest, &strayed).unwrap();
}

async fn redeem(
    alice: &Running,
    code: &str,
    email: &str,
) -> agency_core::Result<agency_proto::claim::ClaimStatus> {
    let key = AccountKey::from_seed([0x81; 32]);
    claims::redeem(
        &alice.node,
        &ClaimInput::signed(code, &key, "Firefox"),
        email,
    )
    .await
}

fn carols_seat_is_in_the_org(alice: &Running) -> bool {
    alice
        .node
        .store()
        .load_org(&acme())
        .unwrap()
        .unwrap()
        .body
        .seats
        .iter()
        .any(|one| one.id == id("carol"))
}

#[tokio::test]
async fn a_join_with_a_seat_invite_ends_the_links_of_the_seat_it_takes_and_a_returned_seat_has_none(
) {
    let alice = with_seats().await;
    let earlier = link_for(&alice, "carol", "carol@example.com");
    let dan = link_for(&alice, "dan", "dan@example.com");
    let bob = node("bob", memory_runtime().0).await;
    let invite = invite_for_seat(&alice.node, &acme(), id("carol"), Role::Member).unwrap();
    let joined = join(&bob.node, &invite, |_| true).await.unwrap();
    assert!(matches!(joined, Joined::Member(_)), "{joined:?}");
    assert!(!carols_seat_is_in_the_org(&alice), "the join took the seat");
    assert_eq!(
        links(&alice),
        vec![id("dan")],
        "carol's link ended with the seat; dan's stays"
    );
    assert!(alice
        .node
        .store()
        .load_claim(&code_digest(&earlier))
        .unwrap()
        .is_none());

    // A link of the seat made while it is held, as an older node could, is ended when the seat comes back.
    stray_link(&alice, &dan, "carol");
    remove_member_to_seat(&alice.node, &acme(), &id("bob"), &[id("alice")]).unwrap();
    assert!(carols_seat_is_in_the_org(&alice), "the seat came back");
    assert!(links(&alice).is_empty(), "{:?}", links(&alice));
    for old in [&earlier, &dan] {
        let refused = redeem(&alice, old, "carol@example.com").await.unwrap_err();
        assert_eq!(refused.kind, ErrorKind::NotFound, "{refused:?}");
    }
}

#[tokio::test]
async fn a_join_the_owner_signs_later_ends_the_links_of_the_seat_it_takes() {
    let alice = with_seats().await;
    link_for(&alice, "carol", "carol@example.com");
    alice.root_keys.ask_presence(true);
    let bob = node("bob", memory_runtime().0).await;
    let invite = invite_for_seat(&alice.node, &acme(), id("carol"), Role::Member).unwrap();
    let joined = join(&bob.node, &invite, |_| true).await.unwrap();
    assert!(matches!(joined, Joined::Waiting(_)), "{joined:?}");
    assert_eq!(
        links(&alice),
        vec![id("carol")],
        "held: the seat is still there, and so is its link"
    );

    let held: Vec<String> = pending_root::waiting(&alice.node)
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect();
    pending_root::sign_held(&alice.node, &acme(), &held)
        .await
        .unwrap();
    assert!(!carols_seat_is_in_the_org(&alice));
    assert!(
        links(&alice).is_empty(),
        "signed: the seat is taken, and its link ended"
    );
}

#[tokio::test]
async fn hosting_a_seat_directly_or_merging_it_into_a_member_ends_its_links() {
    let alice = with_seats().await;
    let carol = link_for(&alice, "carol", "carol@example.com");
    let key = AccountKey::from_seed([0x82; 32]);
    let device = Device::new(
        key.public().device_id(),
        "Laptop".into(),
        key.public(),
        Timestamp::parse(&alice.node.now_text()).unwrap(),
    );
    seats::host_seat(
        &alice.node,
        &acme(),
        &id("carol"),
        device,
        "carol@example.com",
    )
    .unwrap();
    assert!(
        links(&alice).iter().all(|seat| seat != &id("carol")),
        "{:?}",
        links(&alice)
    );
    assert!(alice
        .node
        .store()
        .load_claim(&code_digest(&carol))
        .unwrap()
        .is_none());

    let dan = link_for(&alice, "dan", "dan@example.com");
    let _bob = common::joined_bob(&alice).await;
    seats::merge_seat(&alice.node, &acme(), &id("dan"), &id("bob")).unwrap();
    assert!(links(&alice).is_empty(), "{:?}", links(&alice));
    assert!(alice
        .node
        .store()
        .load_claim(&code_digest(&dan))
        .unwrap()
        .is_none());
}

/// A link that cannot be ended stops the removal before anything is signed: the seat is still in the org, the link is
/// still its link, and the removal that is tried again once the store can be written goes through.
#[tokio::test]
async fn a_link_that_cannot_be_ended_leaves_the_seat_in_the_org_and_a_retry_removes_it() {
    let alice = with_seats().await;
    let code = link_for(&alice, "carol", "carol@example.com");
    let claims_dir = alice.data_dir().join("claims");
    std::fs::set_permissions(&claims_dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    let failed = seats::remove_seat(&alice.node, &acme(), &id("carol"));
    std::fs::set_permissions(&claims_dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(failed.is_err(), "the link could not be ended");
    assert!(
        carols_seat_is_in_the_org(&alice),
        "no version without the seat was signed"
    );
    assert!(alice
        .node
        .store()
        .load_claim(&code_digest(&code))
        .unwrap()
        .is_some());

    seats::remove_seat(&alice.node, &acme(), &id("carol")).unwrap();
    assert!(!carols_seat_is_in_the_org(&alice));
    assert!(links(&alice).is_empty());
}

/// The links end before the version that takes the seat is signed: a join the root key refuses to sign, at once or in a
/// signing run, has ended them already, and it costs the owner only a new link.
#[tokio::test]
async fn a_join_the_root_key_does_not_sign_has_ended_the_links_of_its_seat() {
    let alice = with_seats().await;
    link_for(&alice, "carol", "carol@example.com");
    let bob = node("bob", memory_runtime().0).await;
    let invite = invite_for_seat(&alice.node, &acme(), id("carol"), Role::Member).unwrap();
    alice.root_keys.refuse(true);
    let refused = join(&bob.node, &invite, |_| true).await;
    assert!(refused.is_err(), "{refused:?}");
    assert!(carols_seat_is_in_the_org(&alice), "nothing was signed");
    assert!(
        links(&alice).is_empty(),
        "the link ended before the signing: {:?}",
        links(&alice)
    );
}

/// A signing run the owner declines at the presence prompt signs nothing, so the seat and its links stay as they were.
#[tokio::test]
async fn a_signing_run_the_owner_declines_at_the_prompt_leaves_the_seat_and_its_links() {
    let alice = with_seats().await;
    link_for(&alice, "carol", "carol@example.com");
    alice.root_keys.ask_presence(true);
    let bob = node("bob", memory_runtime().0).await;
    let invite = invite_for_seat(&alice.node, &acme(), id("carol"), Role::Member).unwrap();
    join(&bob.node, &invite, |_| true).await.unwrap();
    assert_eq!(links(&alice), vec![id("carol")]);

    alice.root_keys.refuse(true);
    let held: Vec<String> = pending_root::waiting(&alice.node)
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect();
    let run = pending_root::sign_held(&alice.node, &acme(), &held).await;
    assert!(run.is_err(), "the key did not sign");
    assert!(carols_seat_is_in_the_org(&alice), "nothing was signed");
    assert_eq!(links(&alice), vec![id("carol")], "no signature began");
}

/// A change that knows nothing of claims, as a use case added later would be, still ends the links of the seat it takes
/// out: the ending is in the signing of a version, not in each use case that changes seats.
#[tokio::test]
async fn a_change_that_knows_nothing_of_claims_ends_the_links_of_the_seat_it_takes_out() {
    let alice = with_seats().await;
    link_for(&alice, "carol", "carol@example.com");
    link_for(&alice, "dan", "dan@example.com");

    orgs::amend(&alice.node, &acme(), |body| {
        body.seats.retain(|one| one.id != id("carol"));
        Ok(())
    })
    .unwrap();

    assert_eq!(
        links(&alice),
        vec![id("dan")],
        "only the seat that left lost its link"
    );
}

/// A seat that is put back under an id a link was made for starts with none, however it is put back.
#[tokio::test]
async fn a_seat_put_back_by_a_change_that_knows_nothing_of_claims_starts_with_no_link() {
    let alice = with_seats().await;
    let code = link_for(&alice, "carol", "carol@example.com");
    stray_link(&alice, &code, "erin");
    assert_eq!(
        links(&alice),
        vec![id("erin")],
        "a link of a seat the org does not have"
    );

    orgs::amend(&alice.node, &acme(), |body| {
        body.seats.push(Seat::new(id("erin"), "Erin"));
        Ok(())
    })
    .unwrap();

    assert!(links(&alice).is_empty(), "{:?}", links(&alice));
}
