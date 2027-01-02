//! The last line of a conversation in the list of agents (`last.text`): the newest entry's words as one short line, made
//! by the node, left out for a reply held back, whose words were never kept.
mod common;

use agency_core::conversations::{store, ConversationRecord, RecordEntry};
use common::talk::ready;
use common::{body, get, id, Running, TOKEN};
use reqwest::StatusCode;
use serde_json::Value;

fn record(at: &str, entry: RecordEntry) -> ConversationRecord {
    ConversationRecord {
        member: id("alice"),
        participant: "lead".into(),
        at: at.into(),
        taken_at: at.into(),
        entry,
        seq: 0,
        handed: None,
    }
}

fn reply_saying(text: &str) -> RecordEntry {
    RecordEntry::Reply {
        id: "r-1".into(),
        text: text.into(),
        in_reply_to: vec![],
    }
}

/// The list's row of `lead` after the conversation holds `entries`, the last at 12:00:02.
async fn row_after(alice: &Running, entries: Vec<RecordEntry>) -> Value {
    let records = entries
        .into_iter()
        .enumerate()
        .map(|(index, entry)| record(&format!("2026-11-24T12:00:0{index}Z"), entry))
        .collect();
    store(&alice.node, &id("acme"), &id("app"), records).unwrap();
    let (status, list) = body(
        get(alice, "/api/conversations")
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{list}");
    list["agents"][0].clone()
}

#[tokio::test]
async fn the_last_line_is_the_first_line_of_the_newest_reply() {
    let (alice, _, _) = ready().await;
    let row = row_after(
        &alice,
        vec![
            reply_saying("Older words."),
            reply_saying("\n  Done: the fix is in.\n\nDetails below."),
        ],
    )
    .await;
    assert_eq!(row["last"]["kind"], "reply");
    assert_eq!(row["last"]["text"], "Done: the fix is in.", "{row}");
}

#[tokio::test]
async fn the_last_line_is_the_accounts_own_message_when_that_is_the_newest() {
    let (alice, _, _) = ready().await;
    let message = RecordEntry::Message {
        id: agency_proto::EnvelopeId::from_bytes([1; 16]),
        text: "Where  are\twe?".into(),
        state: agency_core::conversations::MessageState::Delivered,
        reason: None,
        is_unconfirmed: false,
    };
    let row = row_after(&alice, vec![reply_saying("Older words."), message]).await;
    assert_eq!(row["last"]["kind"], "message");
    assert_eq!(row["last"]["text"], "Where are we?", "{row}");
}

#[tokio::test]
async fn a_reply_held_back_is_said_held_with_no_last_line_and_never_the_one_before_it() {
    let (alice, _, _) = ready().await;
    let held = RecordEntry::Held {
        id: "r-2".into(),
        in_reply_to: vec![],
    };
    let row = row_after(&alice, vec![reply_saying("Older words."), held]).await;
    assert_eq!(row["last"]["kind"], "held", "{row}");
    assert!(row["last"].get("text").is_none(), "{row}");
}

#[tokio::test]
async fn a_long_line_is_cut_by_the_node_and_hidden_characters_are_made_printable() {
    let (alice, _, _) = ready().await;
    let long = format!("{}\u{202e}tail", "a".repeat(200));
    let row = row_after(&alice, vec![reply_saying(&long)]).await;
    let text = row["last"]["text"].as_str().unwrap();
    assert_eq!(text.chars().count(), 160, "{text}");
    assert!(text.ends_with('…'));
    let short = row_after(&alice, vec![reply_saying("safe\u{202e}evil")]).await;
    assert_eq!(short["last"]["text"], "safe?evil", "{short}");
}

#[tokio::test]
async fn a_reply_with_nothing_on_any_line_has_no_last_line() {
    let (alice, _, _) = ready().await;
    let row = row_after(&alice, vec![reply_saying(" \n\t\n ")]).await;
    assert_eq!(row["last"]["kind"], "reply");
    assert!(row["last"].get("text").is_none(), "{row}");
}
