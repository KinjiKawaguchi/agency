//! The note of when the node took a recovery's start is read whole or the read fails (agency#2905): a note that is there
//! and cannot be read is never taken for no note, by the client's read of the node, the owner's notice, or the finish.
mod common;

use agency_core::client::me;
use agency_core::orgs;
use agency_core::push::notify_waiting;
use agency_core::ErrorKind;
use agency_proto::clock::Duration;
use agency_proto::org::RECOVERY_WAIT_SECONDS;
use common::recovery::{break_note, finish, started};
use common::{alice, id};

#[tokio::test]
async fn the_nodes_read_of_the_owner_fails_while_the_note_of_a_started_recovery_cannot_be_read() {
    let (alice, _) = alice().await;
    let (_, start) = started(&alice).await;
    assert!(me(&alice.node).is_ok());
    let (path, broken) = break_note(&alice, &start);

    let error = me(&alice.node).unwrap_err();

    assert!(error.message.contains("could not be read"), "{error:?}");
    assert!(
        !error.message.contains("not a time"),
        "what it holds is not in it: {error:?}"
    );
    assert_eq!(
        std::fs::read_to_string(path).unwrap(),
        broken,
        "the file is as it was"
    );
}

#[tokio::test]
async fn the_owners_notice_of_a_started_recovery_fails_while_its_note_cannot_be_read() {
    let (alice, _) = alice().await;
    let (_, start) = started(&alice).await;
    break_note(&alice, &start);

    let error = notify_waiting(&alice.node).await.unwrap_err();

    assert!(error.message.contains("could not be read"), "{error:?}");
}

#[tokio::test]
async fn a_finish_is_refused_while_the_note_of_its_start_cannot_be_read_and_not_for_the_want_of_one(
) {
    let (alice, _) = alice().await;
    let (words, start) = started(&alice).await;
    break_note(&alice, &start);
    alice
        .clock
        .advance(Duration::seconds(RECOVERY_WAIT_SECONDS));

    let error = orgs::receive(&alice.node, finish(&start, &words))
        .await
        .unwrap_err();

    assert_ne!(
        error.kind,
        ErrorKind::Conflict,
        "it is not 'no record': {error:?}"
    );
    assert!(error.message.contains("could not be read"), "{error:?}");
    let kept = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    assert_eq!(kept.digest(), start.digest(), "the start is still the head");
}
