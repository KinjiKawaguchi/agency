//! The account's read marks of its conversations (`unread` in the list, and `POST …/conversations/<target>/read`): the
//! node counts the replies after the mark, the mark moves only forward, it is the account's and not a device's, and a
//! conversation never marked counts only what the node took after it began keeping marks.
mod common;

use agency_core::conversations::{
    store, with_state, ConversationRecord, MessageState, RecordEntry,
};
use agency_proto::EnvelopeId;
use common::talk::ready;
use common::{body, get, id, post, Running, TOKEN};
use reqwest::StatusCode;
use serde_json::{json, Value};

const READ: &str = "/api/orgs/acme/teams/app/conversations/lead/read";

fn record(taken_at: &str, entry: RecordEntry) -> ConversationRecord {
    ConversationRecord {
        member: id("alice"),
        participant: "lead".into(),
        at: taken_at.into(),
        taken_at: taken_at.into(),
        entry,
        seq: 0,
        handed: None,
    }
}

fn reply(name: &str) -> RecordEntry {
    RecordEntry::Reply {
        id: name.into(),
        text: format!("{name} says hello"),
        in_reply_to: vec![],
    }
}

fn held(name: &str) -> RecordEntry {
    RecordEntry::Held {
        id: name.into(),
        in_reply_to: vec![],
    }
}

fn message() -> RecordEntry {
    RecordEntry::Message {
        id: EnvelopeId::from_bytes([9; 16]),
        text: "Where are we?".into(),
        state: MessageState::Delivered,
        reason: None,
        is_unconfirmed: false,
    }
}

/// Keeps `entries` as the conversation, each taken a second after the one before it, the first after the node began
/// keeping marks (the test node's clock is at 12:00:00).
fn keep(alice: &Running, entries: Vec<RecordEntry>) {
    let records = entries
        .into_iter()
        .enumerate()
        .map(|(index, entry)| record(&format!("2026-11-24T12:00:{:02}Z", index + 1), entry))
        .collect();
    store(&alice.node, &id("acme"), &id("app"), records).unwrap();
}

async fn unread(alice: &Running) -> Value {
    let (status, list) = body(
        get(alice, "/api/conversations")
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{list}");
    list["agents"][0]["unread"].clone()
}

async fn mark(alice: &Running, through: &str) -> (StatusCode, Value) {
    body(
        post(alice, READ, &json!({ "through": through }))
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await
}

#[tokio::test]
async fn a_conversation_never_marked_counts_the_replies_and_held_replies_after_the_node_began() {
    let (alice, _, _) = ready().await;
    keep(
        &alice,
        vec![reply("r-1"), message(), held("r-2"), reply("r-3")],
    );
    assert_eq!(
        unread(&alice).await,
        3,
        "the account's own message is not one"
    );
}

#[tokio::test]
async fn replies_taken_before_the_node_began_keeping_marks_are_read() {
    let (alice, _, _) = ready().await;
    let before = record("2026-11-24T11:59:59Z", reply("r-0"));
    let after = record("2026-11-24T12:00:01Z", reply("r-1"));
    store(&alice.node, &id("acme"), &id("app"), vec![before, after]).unwrap();
    assert_eq!(unread(&alice).await, 1);
}

#[tokio::test]
async fn a_mark_counts_only_the_replies_after_its_entry_and_answers_the_new_count() {
    let (alice, _, _) = ready().await;
    keep(
        &alice,
        vec![
            reply("r-1"),
            reply("r-2"),
            message(),
            reply("r-3"),
            reply("r-4"),
        ],
    );
    let (status, answer) = mark(&alice, "r-2").await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer, json!({ "unread": 2 }));
    assert_eq!(unread(&alice).await, 2);
    let (_, answer) = mark(&alice, "r-4").await;
    assert_eq!(answer, json!({ "unread": 0 }));
    assert_eq!(unread(&alice).await, 0);
}

/// The `unread` and `firstUnread` of the open conversation.
async fn opened(alice: &Running) -> (Value, Value) {
    let path = "/api/orgs/acme/teams/app/conversations/lead";
    let request = get(alice, path).header("x-agency-token", TOKEN);
    let (status, answer) = body(request.send().await.unwrap()).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    (answer["unread"].clone(), answer["firstUnread"].clone())
}

#[tokio::test]
async fn an_open_conversation_names_the_first_new_reply_and_counts_them_as_the_list_does() {
    let (alice, _, _) = ready().await;
    keep(
        &alice,
        vec![reply("r-1"), message(), held("r-2"), reply("r-3")],
    );
    assert_eq!(opened(&alice).await, (json!(3), json!("r-1")));
    mark(&alice, "r-1").await;
    assert_eq!(opened(&alice).await, (json!(2), json!("r-2")), "held too");
    assert_eq!(unread(&alice).await, 2);
    mark(&alice, "r-3").await;
    assert_eq!(opened(&alice).await, (json!(0), Value::Null));
}

#[tokio::test]
async fn a_reply_whose_time_cannot_be_read_is_in_no_answer_and_is_not_counted() {
    let (alice, _, _) = ready().await;
    let broken = ConversationRecord {
        at: "yesterday".into(),
        ..record("2026-11-24T12:00:01Z", reply("r-1"))
    };
    let whole = record("2026-11-24T12:00:02Z", reply("r-2"));
    store(&alice.node, &id("acme"), &id("app"), vec![broken, whole]).unwrap();
    assert_eq!(opened(&alice).await, (json!(1), json!("r-2")));
    assert_eq!(unread(&alice).await, 1);
}

#[tokio::test]
async fn a_conversation_is_read_without_its_new_replies_when_the_marks_cannot_be() {
    let (alice, _, _) = ready().await;
    keep(&alice, vec![reply("r-1")]);
    std::fs::write(alice.data_dir().join("conversation-reads.json"), "{ no").unwrap();
    assert_eq!(opened(&alice).await, (Value::Null, Value::Null));
}

#[tokio::test]
async fn a_row_says_where_the_last_message_is_and_nothing_of_a_reply() {
    let (alice, _, _) = ready().await;
    for (state, said) in [
        (MessageState::Queued, "queued"),
        (MessageState::Delivered, "delivered"),
        (MessageState::Expired, "expired"),
        (MessageState::Refused, "refused"),
    ] {
        let last = RecordEntry::Message {
            id: EnvelopeId::from_bytes([9; 16]),
            text: "Where are we?".into(),
            state,
            reason: None,
            is_unconfirmed: false,
        };
        keep(&alice, vec![reply("r-1"), last]);
        assert_eq!(last_state(&alice).await, json!(said));
    }
    keep(&alice, vec![message(), reply("r-1")]);
    assert_eq!(last_state(&alice).await, Value::Null);
}

async fn last_state(alice: &Running) -> Value {
    let request = get(alice, "/api/conversations").header("x-agency-token", TOKEN);
    let (_, list) = body(request.send().await.unwrap()).await;
    list["agents"][0]["last"]["state"].clone()
}

#[tokio::test]
async fn a_mark_only_moves_forward() {
    let (alice, _, _) = ready().await;
    keep(&alice, vec![reply("r-1"), reply("r-2"), reply("r-3")]);
    assert_eq!(mark(&alice, "r-3").await.1, json!({ "unread": 0 }));
    let (status, answer) = mark(&alice, "r-1").await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(
        answer,
        json!({ "unread": 0 }),
        "an older mark changes nothing"
    );
    assert_eq!(unread(&alice).await, 0);
}

#[tokio::test]
async fn a_message_can_be_the_entry_a_mark_goes_through() {
    let (alice, _, _) = ready().await;
    keep(&alice, vec![reply("r-1"), message(), reply("r-2")]);
    let id = EnvelopeId::from_bytes([9; 16]);
    assert_eq!(mark(&alice, id.as_str()).await.1, json!({ "unread": 1 }));
}

#[tokio::test]
async fn replies_after_a_mark_whose_entry_was_since_pruned_are_still_counted() {
    let (alice, _, _) = ready().await;
    keep(&alice, vec![reply("r-1"), reply("r-2")]);
    assert_eq!(mark(&alice, "r-2").await.1, json!({ "unread": 0 }));
    let kept = alice
        .node
        .store()
        .conversation(&id("acme"), &id("app"))
        .unwrap();
    let without_the_marked: Vec<ConversationRecord> = kept
        .into_iter()
        .filter(|one| !matches!(&one.entry, RecordEntry::Reply { id, .. } if id == "r-2"))
        .collect();
    let later = record("2026-11-24T12:01:00Z", reply("r-3"));
    store(
        &alice.node,
        &id("acme"),
        &id("app"),
        [without_the_marked, vec![later]].concat(),
    )
    .unwrap();
    assert_eq!(unread(&alice).await, 1);
}

#[tokio::test]
async fn an_entry_the_conversation_does_not_hold_is_not_found_and_a_body_must_be_the_one_field() {
    let (alice, _, _) = ready().await;
    keep(&alice, vec![reply("r-1")]);
    assert_eq!(mark(&alice, "r-9").await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        mark(&alice, "r-").await.0,
        StatusCode::NOT_FOUND,
        "an entry is named by its whole id, never by the start of it"
    );
    assert_eq!(mark(&alice, "").await.0, StatusCode::BAD_REQUEST);
    for extra in [json!({ "through": "r-1", "device": "phone" }), json!({})] {
        let (status, answer) = body(
            post(&alice, READ, &extra)
                .header("x-agency-token", TOKEN)
                .send()
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{extra}: {answer}");
    }
    assert_eq!(unread(&alice).await, 1, "nothing moved");
    let other = "/api/orgs/acme/teams/app/conversations/nobody/read";
    let (status, _) = body(
        post(&alice, other, &json!({ "through": "r-1" }))
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_guest_moves_no_mark_and_a_write_needs_the_token() {
    use common::guests::{call, with_guest, CAROL};
    let (alice, _) = with_guest().await;
    let (status, _) = call(
        &alice,
        reqwest::Method::POST,
        READ,
        CAROL,
        Some(json!({ "through": "r-1" })),
    )
    .await;
    assert_eq!(status, 403);
    let (status, _) = body(
        post(&alice, READ, &json!({ "through": "r-1" }))
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert!(
        status == StatusCode::FORBIDDEN || status == StatusCode::UNAUTHORIZED,
        "no write token: {status}"
    );
}

#[tokio::test]
async fn a_message_whose_state_changes_is_numbered_anew_and_a_mark_through_it_leaves_the_replies_after_it_unread(
) {
    let (alice, _, _) = ready().await;
    let queued = RecordEntry::Message {
        id: EnvelopeId::from_bytes([9; 16]),
        text: "Where are we?".into(),
        state: MessageState::Queued,
        reason: None,
        is_unconfirmed: false,
    };
    keep(&alice, vec![queued, reply("r-2")]);
    let kept = alice
        .node
        .store()
        .conversation(&id("acme"), &id("app"))
        .unwrap();
    let expired = with_state(
        kept,
        &EnvelopeId::from_bytes([9; 16]),
        MessageState::Expired,
        None,
    );
    store(&alice.node, &id("acme"), &id("app"), expired).unwrap();
    let records = alice
        .node
        .store()
        .conversation(&id("acme"), &id("app"))
        .unwrap();
    let seq_of = |wanted: &str| {
        records
            .iter()
            .find(|one| match &one.entry {
                RecordEntry::Message { .. } => wanted == "message",
                RecordEntry::Reply { .. } => wanted == "reply",
                RecordEntry::Held { .. } => false,
            })
            .unwrap()
            .seq
    };
    assert!(
        seq_of("message") > seq_of("reply"),
        "the state change numbered the message past the reply kept after it"
    );
    let message = EnvelopeId::from_bytes([9; 16]);
    assert_eq!(
        mark(&alice, message.as_str()).await.1,
        json!({ "unread": 1 })
    );
    assert_eq!(
        mark(&alice, "r-2").await.1,
        json!({ "unread": 0 }),
        "a later mark through the reply still moves"
    );
}

#[tokio::test]
async fn a_mark_through_a_message_reads_the_replies_held_back_before_it_too() {
    let (alice, _, _) = ready().await;
    keep(&alice, vec![held("h-1"), message(), reply("r-2")]);
    let message = EnvelopeId::from_bytes([9; 16]);
    assert_eq!(
        mark(&alice, message.as_str()).await.1,
        json!({ "unread": 1 })
    );
}

#[tokio::test]
async fn the_node_starting_again_keeps_the_marks_and_the_time_it_began() {
    let (alice, _, _) = ready().await;
    keep(&alice, vec![reply("r-1"), reply("r-2"), reply("r-3")]);
    assert_eq!(mark(&alice, "r-2").await.1, json!({ "unread": 1 }));
    let kept = alice.node.store().conversation_reads().unwrap().unwrap();
    agency_core::conversations::begin_reads(&alice.node).unwrap();
    assert_eq!(
        alice.node.store().conversation_reads().unwrap().unwrap(),
        kept,
        "a start keeps what an earlier one wrote"
    );
    assert_eq!(unread(&alice).await, 1);
}

#[tokio::test]
async fn a_mark_is_kept_for_the_org_the_team_and_the_target() {
    let (alice, _, _) = ready().await;
    keep(&alice, vec![reply("r-1")]);
    mark(&alice, "r-1").await;
    let reads = alice.node.store().conversation_reads().unwrap().unwrap();
    assert_eq!(
        reads.marks.keys().collect::<Vec<_>>(),
        ["acme/app/lead"],
        "two teams with the same target must not share a mark"
    );
}

#[tokio::test]
async fn a_reply_whose_intake_time_cannot_be_read_counts_as_new() {
    let (alice, _, _) = ready().await;
    let odd = ConversationRecord {
        taken_at: "not a time".into(),
        ..record("2026-11-24T12:00:01Z", reply("r-1"))
    };
    store(&alice.node, &id("acme"), &id("app"), vec![odd]).unwrap();
    assert_eq!(unread(&alice).await, 1);
    assert_eq!(opened(&alice).await, (json!(1), json!("r-1")));
}

/// A data directory with a key and a configuration, and `contents` as its read marks.
fn data_holding(dir: &std::path::Path, contents: &[u8]) -> agency_adapters::files::DataDir {
    use agency_core::config::{Account, NodeConfig};
    use agency_core::ports::ConfigStore as _;
    let data = agency_adapters::files::DataDir::new(dir.join("node"));
    data.create_key().unwrap();
    let account = Account {
        id: id("alice"),
        label: "Alice".into(),
    };
    let config = NodeConfig::new("http://127.0.0.1:1", "127.0.0.1:1", account, "scrum");
    data.save_config(&config).unwrap();
    std::fs::write(data.root().join("conversation-reads.json"), contents).unwrap();
    data
}

#[test]
fn a_node_does_not_open_over_read_marks_it_cannot_read_and_leaves_them_as_they_were() {
    let cut_short = br#"{"since":"2026-12-01T00:00:00Z","marks":{"acme/app/le"#;
    let seq_a_string =
        br#"{"since":"2026-12-01T00:00:00Z","marks":{"acme/app/lead":{"id":"r-1","seq":"3"}}}"#;
    for contents in [&b"not json"[..], cut_short, seq_a_string] {
        let dir = tempfile::tempdir().unwrap();
        let data = data_holding(dir.path(), contents);
        let path = data.root().join("conversation-reads.json");
        let error = match agency_node::open(data, agency_node::Overrides::default()) {
            Ok(_) => panic!("the node opened over {}", String::from_utf8_lossy(contents)),
            Err(error) => format!("{error:#}"),
        };
        assert!(
            error.contains("conversation-reads.json") && error.contains("could not be read"),
            "{error}"
        );
        assert_eq!(
            std::fs::read(&path).unwrap(),
            contents,
            "the file is left as it was"
        );
    }
}

#[test]
fn a_node_with_no_read_marks_opens_and_begins_them() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_holding(dir.path(), b"");
    let path = data.root().join("conversation-reads.json");
    std::fs::remove_file(&path).unwrap();
    agency_node::open(data, agency_node::Overrides::default()).unwrap();
    let begun: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(begun["marks"], json!({}));
    assert!(begun["since"].is_string(), "{begun}");
}

/// A mark goes only through an entry of the account's own conversation: another member's entry with the same agent of
/// the same team is not found, and moves nothing.
#[tokio::test]
async fn an_entry_of_another_members_conversation_is_not_found_and_moves_no_mark() {
    let (alice, _, _) = ready().await;
    let records = vec![
        record("2026-11-24T12:00:01Z", reply("r-1")),
        ConversationRecord {
            member: id("bob"),
            ..record("2026-11-24T12:00:02Z", reply("r-bob"))
        },
    ];
    store(&alice.node, &id("acme"), &id("app"), records).unwrap();
    assert_eq!(mark(&alice, "r-bob").await.0, StatusCode::NOT_FOUND);
    let reads = alice.node.store().conversation_reads().unwrap().unwrap();
    assert!(reads.marks.is_empty(), "nothing moved: {:?}", reads.marks);
    assert_eq!(unread(&alice).await, 1, "bob's reply is not alice's");
}
