//! A pass of the owner's notices fails while a file it reads cannot be read, and tells nothing of the rest (agency#2905).
mod common;

use agency_core::push::notify_waiting;
use common::alice;

#[tokio::test]
async fn the_pass_fails_while_a_change_held_for_the_owner_cannot_be_read() {
    let (alice, _) = alice().await;
    let dir = alice.data_dir().join("pending-root");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("held.json"), "{ not a held change").unwrap();

    let error = notify_waiting(&alice.node).await.unwrap_err();

    assert!(error.message.contains("could not be read"), "{error:?}");
}
