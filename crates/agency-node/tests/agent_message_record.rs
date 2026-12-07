//! `agency agent-message-record`: the record the addressee's node keeps of an agent message, read from its files for
//! the team's runtime to check a message against before it puts it into a session (agency#1373). Bob's agent writes
//! to alice's team `app`; the command runs on alice's data directory, with no running node in it.
mod common;

use agency_core::agent_messages::{send, Outgoing, Sent, TakenRecord};
use agency_proto::digest::sha256_hex;
use agency_proto::EnvelopeId;
use common::talk::two_teams;
use common::{agency_in, id};
use serde_json::{json, Value};
use std::path::Path;

fn review() -> Outgoing {
    Outgoing {
        from_team: id("web"),
        from: "reviewer".into(),
        team: id("app"),
        to: "author".into(),
        text: "Line 40 drops the error.\nSee the test.".into(),
        in_reply_to: None,
    }
}

/// Runs the command on `dir`, off the async runtime: its exit status, and its one line of output as JSON (or null).
async fn record(dir: &Path, team: &str, id: &str) -> (bool, Value) {
    let mut command = agency_in(dir);
    command.args([
        "agent-message-record",
        "--org",
        "acme",
        "--team",
        team,
        "--id",
        id,
    ]);
    let output = tokio::task::spawn_blocking(move || command.output().unwrap())
        .await
        .unwrap();
    let printed = String::from_utf8(output.stdout).unwrap();
    let said = serde_json::from_str(printed.trim()).unwrap_or(Value::Null);
    (output.status.success(), said)
}

#[tokio::test]
async fn the_record_of_a_taken_message_has_its_sender_addressee_time_and_text_hash() {
    let (alice, _, bob, _) = two_teams().await;
    let Sent::Taken(message) = send(&bob.node, &id("acme"), review()).await.unwrap() else {
        panic!("taken")
    };
    let sent = bob.node.store().agent_messages_sent(&id("acme")).unwrap();
    let at = sent[0].message.at.clone();

    let (is_ok, said) = record(&alice.data_dir(), "app", message.as_str()).await;
    assert!(is_ok, "{said}");
    let taken_at = said["record"]["takenAt"].clone();
    assert!(taken_at.is_string(), "{said}");
    assert_eq!(
        said,
        json!({ "record": {
            "id": message.as_str(),
            "fromTeam": "web",
            "from": "reviewer",
            "to": "author",
            "at": at,
            "textSha256": sha256_hex("Line 40 drops the error.\nSee the test.".as_bytes()),
            "takenAt": taken_at,
            "isHanded": true,
            "isRefused": false,
        }})
    );
}

#[tokio::test]
async fn no_record_is_null_and_a_file_that_cannot_be_read_is_an_error() {
    let (alice, _, bob, _) = two_teams().await;
    send(&bob.node, &id("acme"), review()).await.unwrap();
    let unknown = EnvelopeId::from_bytes([7; 16]);
    let (is_ok, said) = record(&alice.data_dir(), "app", unknown.as_str()).await;
    assert!(is_ok);
    assert_eq!(said, json!({ "record": null }));
    let (is_ok, said) = record(&alice.data_dir(), "ops", unknown.as_str()).await;
    assert_eq!(
        (is_ok, said),
        (true, json!({ "record": null })),
        "a team with no file"
    );

    let file = alice.data_dir().join("agent-messages/acme/app.taken.json");
    std::fs::write(&file, "not json").unwrap();
    let (is_ok, said) = record(&alice.data_dir(), "app", unknown.as_str()).await;
    assert_eq!(
        (is_ok, said),
        (false, Value::Null),
        "a malformed file is no null"
    );
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    let (is_ok, said) = record(&alice.data_dir(), "app", unknown.as_str()).await;
    assert_eq!(
        (is_ok, said),
        (false, Value::Null),
        "an unreadable file is no null"
    );

    let (is_ok, _) = record(&alice.data_dir(), "app", "not-an-id").await;
    assert!(!is_ok, "a malformed id");
}

#[tokio::test]
async fn a_refused_message_is_said_to_be_refused() {
    let (alice, _, _, _) = two_teams().await;
    let refused = TakenRecord {
        id: EnvelopeId::from_bytes([8; 16]),
        taken_at: alice.node.now_text(),
        from_team: id("web"),
        from: "reviewer".into(),
        to: "author".into(),
        is_refused: true,
        is_handed: true,
        at: Some(alice.node.now_text()),
        text_sha256: Some(sha256_hex(b"hi")),
    };
    alice
        .node
        .store()
        .save_agent_messages_taken(&id("acme"), &id("app"), std::slice::from_ref(&refused))
        .unwrap();
    let (is_ok, said) = record(&alice.data_dir(), "app", refused.id.as_str()).await;
    assert!(is_ok, "{said}");
    assert_eq!(
        (&said["record"]["isRefused"], &said["record"]["isHanded"]),
        (&json!(true), &json!(true)),
        "{said}"
    );
}
