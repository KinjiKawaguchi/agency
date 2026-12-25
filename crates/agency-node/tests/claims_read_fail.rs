//! The claim links and the guest records are read whole or the read fails (agency#2905): a link or a record that is
//! there and cannot be read is never taken for none, never left out of a list, never written over, and a new link
//! replaces every older link of its seat by reading all of them.
mod common;

use agency_core::claims;
use agency_core::{guests, seats, ErrorKind};
use agency_proto::claim::ClaimInput;
use agency_proto::digest::sha256_hex;
use agency_proto::seat::Seat;
use agency_proto::AccountKey;
use common::{alice, id, Running};
use std::path::PathBuf;

const CAROL: &str = "carol@example.com";
const BROKEN: &str = "{ not a record";

fn phone() -> AccountKey {
    AccountKey::from_seed([0x71; 32])
}

/// Alice's org with carol's seat and her link; the code of the link.
async fn with_a_link() -> (Running, String) {
    let (alice, _) = alice().await;
    let seat = Seat::new(id("carol"), "Carol (finance)").with_relays(vec![id("alice")]);
    seats::add_seat(&alice.node, &id("acme"), seat).unwrap();
    let link = claims::seat_invite(&alice.node, &id("acme"), id("carol"), CAROL).unwrap();
    let code = link.link.split("code=").nth(1).unwrap().to_owned();
    (alice, code)
}

/// `with_a_link`, redeemed by carol's browser.
async fn with_a_waiting_claim() -> (Running, String) {
    let (alice, code) = with_a_link().await;
    let input = ClaimInput::signed(&code, &phone(), "Phone");
    claims::redeem(&alice.node, &input, CAROL).await.unwrap();
    (alice, code)
}

/// A file in `claims/` that is no link, and where it is.
fn break_claims(alice: &Running) -> PathBuf {
    let path = alice.data_dir().join("claims").join("broken.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, BROKEN).unwrap();
    path
}

fn guest_file(alice: &Running, email: &str) -> PathBuf {
    let name = format!("{}.json", sha256_hex(email.as_bytes()));
    alice.data_dir().join("guests").join(name)
}

fn break_guest(alice: &Running, email: &str) -> PathBuf {
    let path = guest_file(alice, email);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, BROKEN).unwrap();
    path
}

fn says_it_could_not_be_read(error: &agency_core::Error) {
    assert_eq!(error.kind, ErrorKind::Internal, "{error:?}");
    assert!(error.message.contains("could not be read"), "{error:?}");
    assert!(
        !error.message.contains("not a record"),
        "what it holds is not in it: {error:?}"
    );
}

#[tokio::test]
async fn every_read_of_the_links_fails_while_one_of_them_cannot_be_read() {
    let (alice, _) = with_a_waiting_claim().await;
    let path = break_claims(&alice);
    let node = &alice.node;

    says_it_could_not_be_read(&claims::pending(node).unwrap_err());
    says_it_could_not_be_read(&claims::state(node, CAROL).unwrap_err());
    says_it_could_not_be_read(&claims::is_claimant(node, CAROL).unwrap_err());
    says_it_could_not_be_read(&claims::mark_hosted_claims(node).await.unwrap_err());
    let confirmed = claims::confirm(node, &id("acme"), &id("carol"), "x").await;
    says_it_could_not_be_read(&confirmed.unwrap_err());
    says_it_could_not_be_read(
        &claims::reject(node, &id("acme"), &id("carol"))
            .await
            .unwrap_err(),
    );
    assert_eq!(
        std::fs::read_to_string(path).unwrap(),
        BROKEN,
        "the file is as it was"
    );
}

#[tokio::test]
async fn a_new_link_is_not_made_while_a_link_cannot_be_read_and_the_older_one_stays() {
    let (alice, code) = with_a_link().await;
    let before = alice.node.store().claims().unwrap();
    break_claims(&alice);

    let error = claims::seat_invite(&alice.node, &id("acme"), id("carol"), CAROL).unwrap_err();

    says_it_could_not_be_read(&error);
    let digest = agency_proto::invite::code_digest(&code);
    assert!(alice
        .data_dir()
        .join("claims")
        .join(format!("{digest}.json"))
        .is_file());
    std::fs::remove_file(alice.data_dir().join("claims").join("broken.json")).unwrap();
    assert_eq!(
        alice.node.store().claims().unwrap(),
        before,
        "nothing was added or dropped"
    );
}

#[tokio::test]
async fn a_redeem_of_a_link_that_cannot_be_read_is_no_unknown_link() {
    let (alice, code) = with_a_link().await;
    let digest = agency_proto::invite::code_digest(&code);
    let path = alice
        .data_dir()
        .join("claims")
        .join(format!("{digest}.json"));
    std::fs::write(&path, BROKEN).unwrap();
    let input = ClaimInput::signed(&code, &phone(), "Phone");

    let error = claims::redeem(&alice.node, &input, CAROL)
        .await
        .unwrap_err();

    says_it_could_not_be_read(&error);
    assert_eq!(
        std::fs::read_to_string(path).unwrap(),
        BROKEN,
        "the file is as it was"
    );
}

#[tokio::test]
async fn a_redeem_refuses_while_a_link_cannot_be_read_so_that_no_key_is_taken_for_free() {
    let (alice, code) = with_a_link().await;
    break_claims(&alice);
    let input = ClaimInput::signed(&code, &phone(), "Phone");

    let error = claims::redeem(&alice.node, &input, CAROL)
        .await
        .unwrap_err();

    says_it_could_not_be_read(&error);
}

#[tokio::test]
async fn a_new_link_replaces_every_older_link_of_its_seat_also_one_no_index_ever_named() {
    let (alice, code) = with_a_link().await;
    let digest = agency_proto::invite::code_digest(&code);
    let original = alice
        .data_dir()
        .join("claims")
        .join(format!("{digest}.json"));
    let stray = alice.data_dir().join("claims").join("stray.json");
    std::fs::copy(&original, &stray).unwrap();
    assert_eq!(alice.node.store().claims().unwrap().len(), 2);

    let link = claims::seat_invite(&alice.node, &id("acme"), id("carol"), CAROL).unwrap();

    let now = alice.node.store().claims().unwrap();
    assert_eq!(now.len(), 1, "{now:?}");
    let fresh = link.link.split("code=").nth(1).unwrap();
    assert_eq!(now[0].0, agency_proto::invite::code_digest(fresh));
    assert!(!original.exists() && !stray.exists());
}

#[tokio::test]
async fn an_address_whose_guest_record_cannot_be_read_is_not_taken_as_free_for_a_link() {
    let (alice, _) = alice().await;
    let seat = Seat::new(id("carol"), "Carol (finance)").with_relays(vec![id("alice")]);
    seats::add_seat(&alice.node, &id("acme"), seat).unwrap();
    let path = break_guest(&alice, CAROL);

    let error = claims::seat_invite(&alice.node, &id("acme"), id("carol"), CAROL).unwrap_err();

    says_it_could_not_be_read(&error);
    assert!(
        alice.node.store().claims().unwrap().is_empty(),
        "no link was made"
    );
    assert_eq!(
        std::fs::read_to_string(path).unwrap(),
        BROKEN,
        "the file is as it was"
    );
}

#[tokio::test]
async fn a_confirmation_is_refused_while_the_guest_record_of_its_address_cannot_be_read() {
    let (alice, _) = with_a_waiting_claim().await;
    let before = alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
        .version;
    let path = break_guest(&alice, CAROL);
    let pairing = phone().public().pairing_code();

    let error = claims::confirm(&alice.node, &id("acme"), &id("carol"), &pairing)
        .await
        .unwrap_err();

    says_it_could_not_be_read(&error);
    assert_eq!(
        alice
            .node
            .store()
            .load_org(&id("acme"))
            .unwrap()
            .unwrap()
            .body
            .version,
        before
    );
    assert_eq!(
        std::fs::read_to_string(path).unwrap(),
        BROKEN,
        "the record is not written over"
    );
}

#[tokio::test]
async fn a_guest_record_that_cannot_be_read_admits_no_one_and_is_an_error() {
    let (alice, _) = alice().await;
    break_guest(&alice, CAROL);

    says_it_could_not_be_read(&guests::admit(&alice.node, CAROL).unwrap_err());
    assert_eq!(
        guests::admit(&alice.node, "nobody@example.com").unwrap(),
        None
    );
}

#[tokio::test]
async fn status_names_the_claim_links_and_the_guest_records_that_cannot_be_read() {
    let (alice, _) = with_a_link().await;
    assert!(agency_node::store_files::unreadable_lines(&alice.node).is_empty());
    break_claims(&alice);
    break_guest(&alice, CAROL);

    let lines = agency_node::store_files::unreadable_lines(&alice.node);

    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].contains("claim links") && lines[0].contains("broken.json"),
        "{lines:?}"
    );
    assert!(lines[1].contains("guest records"), "{lines:?}");
    assert!(
        lines
            .iter()
            .all(|line| line.contains("never writes over it")),
        "{lines:?}"
    );
}

#[tokio::test]
async fn the_claims_command_fails_while_a_link_cannot_be_read_and_does_not_say_none_waits() {
    let (alice, _) = with_a_waiting_claim().await;
    break_claims(&alice);

    let output = common::agency_in(&alice.data_dir())
        .arg("claims")
        .output()
        .unwrap();

    let (said, failed) = (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    );
    assert!(!output.status.success(), "{said} {failed}");
    assert!(failed.contains("could not be read"), "{failed}");
    assert!(!said.contains("No claim waits"), "{said}");
}
