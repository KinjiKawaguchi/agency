//! A team's node takes an envelope for seven days after it was signed, and not a second longer
//! (`agency_proto::envelope::MAX_AGE_SECONDS`): a decision that arrives later, by a peer or from the queue it was kept
//! in, is refused as expired before anything is applied. The age check itself is proved by the Kani harnesses of
//! `agency-proto` (`proofs/expiry.rs`); these tests hold the line of the team's node that calls it.
mod common;

use agency_core::decisions::{accept_envelope, Accepted};
use agency_core::devices::add_device;
use agency_core::ErrorKind;
use agency_proto::clock::Duration;
use agency_proto::refusal::RefusalCode;
use agency_proto::AccountKey;
use common::{alice, id, signed_answer, Running};

async fn with_phone() -> (Running, AccountKey) {
    let (alice, _) = alice().await;
    let phone = AccountKey::generate();
    add_device(&alice.node, "Phone", &phone.public(), None)
        .await
        .unwrap();
    (alice, phone)
}

#[tokio::test]
async fn an_envelope_a_second_past_its_seven_days_is_refused_as_expired() {
    let (alice, phone) = with_phone().await;
    let signed = signed_answer(&alice, &phone, "r-1", "a");
    alice
        .clock
        .advance(Duration::days(7) + Duration::seconds(1));

    let refused = accept_envelope(&alice.node, &id("acme"), &id("app"), signed)
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::BadRequest, "{refused:?}");
    assert_eq!(
        refused.code,
        Some(RefusalCode::EnvelopeExpired),
        "{refused:?}"
    );
}

#[tokio::test]
async fn an_envelope_on_the_last_second_of_its_seven_days_is_applied() {
    let (alice, phone) = with_phone().await;
    let signed = signed_answer(&alice, &phone, "r-1", "a");
    alice.clock.advance(Duration::days(7));

    let accepted = accept_envelope(&alice.node, &id("acme"), &id("app"), signed)
        .await
        .unwrap();
    assert_eq!(accepted, Accepted::Applied);
}
