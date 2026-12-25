//! The addressee's node keeps the record of an agent message before it takes the id (agency#1373), and a record left
//! by a store that could not write the id is replaced, never added to, when the message comes again.
mod common;

use agency_core::agent_messages::{send, Outgoing, Sent, TakenRecord};
use common::talk::two_teams;
use common::{id, Running};

fn review() -> Outgoing {
    Outgoing {
        from_team: id("web"),
        from: "reviewer".into(),
        team: id("app"),
        to: "author".into(),
        text: "Line 40 drops the error.".into(),
        in_reply_to: None,
    }
}

fn taken_records(alice: &Running) -> Vec<TakenRecord> {
    alice
        .node
        .store()
        .agent_messages_taken(&id("acme"), &id("app"))
        .unwrap()
}

#[tokio::test]
async fn a_taken_id_the_store_could_not_write_leaves_one_record_that_the_next_notice_replaces() {
    let (alice, app, bob, _) = two_teams().await;
    // The file of taken ids cannot be written: it is put in place through a temporary file of this name, and a directory
    // stands there. The file itself is not there, so it reads as holding no ids.
    let taken_ids =
        agency_adapters::files::temp_path(&alice.data_dir().join("messages-taken.json"));
    std::fs::create_dir(&taken_ids).unwrap();

    let sent = send(&bob.node, &id("acme"), review()).await.unwrap();
    let Sent::Queued(message) = sent else {
        panic!("queued while the id cannot be taken: {sent:?}")
    };
    assert!(app.lock().unwrap().agent_messages.is_empty());
    let records = taken_records(&alice);
    assert_eq!(records.len(), 1, "the record is written before the id");
    assert_eq!(records[0].id, message);
    assert!(!records[0].is_handed);

    std::fs::remove_dir(&taken_ids).unwrap();
    alice
        .clock
        .advance(agency_proto::clock::Duration::seconds(30));
    bob.clock
        .advance(agency_proto::clock::Duration::seconds(30));
    let retold = agency_core::agent_messages::retell_due(&bob.node)
        .await
        .unwrap();
    assert_eq!(retold.taken, 1, "{retold:?}");
    let records = taken_records(&alice);
    assert_eq!(records.len(), 1, "one record of the id: {records:?}");
    assert!(records[0].is_handed);
    assert_eq!(app.lock().unwrap().agent_messages.len(), 1);
}
