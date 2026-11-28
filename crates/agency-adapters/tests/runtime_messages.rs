//! The command runtime's `message` and `conversation` ops: asked only of a runtime that lists both, the message handed
//! over at the top level beside `op`, and every feed checked before any of it is passed on.
mod common;

use agency_adapters::runtime::CommandRuntime;
use agency_core::ports::TeamRuntime;
use agency_proto::conversation::RuntimeMessage;
use agency_proto::org::Root;
use agency_proto::{AccountKey, EnvelopeId, Kind, Message, OrgDefinition, Signed, Timestamp};
use common::*;
use serde_json::{json, Value};

const BOTH: &str = r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide","message","conversation"],"label":"App"}}"#;
const FEED: &str = r#"{"result":{"org":"acme","team":"app","cursor":"c1","truncated":false,"entries":[
  {"id":"c-1","at":"2026-11-29T12:00:04Z","kind":"delivered","member":"owner","participant":"lead","message":"a0b1c2d3e4f5061728394a5b6c7d8e9f"}]}}"#;

fn taking_messages() -> Fake {
    let fake = Fake::new();
    fake.answer("describe", BOTH, 0);
    fake.answer("message", r#"{"result":{}}"#, 0);
    fake.answer("conversation", FEED, 0);
    fake
}

fn handed() -> RuntimeMessage {
    let root = AccountKey::from_seed([7u8; 32]);
    let device = AccountKey::from_seed([9u8; 32]);
    let body = Message {
        id: EnvelopeId::try_from("a0b1c2d3e4f5061728394a5b6c7d8e9f".to_owned()).unwrap(),
        org: id("acme"),
        team: id("app"),
        to: "lead".into(),
        text: "Where are we?".into(),
        in_reply_to: None,
        account: id("alice"),
        at: "2026-11-29T12:00:00Z".into(),
    };
    let definition = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), root.public()),
        "2026-11-24T12:00:00Z".into(),
    );
    RuntimeMessage {
        signed: Signed::sign(Kind::Message, body, id("laptop"), &device).unwrap(),
        definition: Signed::sign(Kind::Org, definition, id("alice"), &root).unwrap(),
        by: id("owner"),
        by_participant: "owner".into(),
        by_label: "Alice".into(),
        expires_at: Timestamp::parse("2026-11-29T13:00:00Z").unwrap(),
    }
}

#[tokio::test]
async fn a_runtime_that_lists_only_one_of_the_ops_is_not_run_for_either() {
    for ops in [
        r#"["describe","view","decide","message"]"#,
        r#"["describe","view","decide","conversation"]"#,
    ] {
        let fake = Fake::new();
        fake.answer(
            "describe",
            &format!(
                r#"{{"result":{{"runtimes":["agency-runtime/1"],"ops":{ops},"label":"App"}}}}"#
            ),
            0,
        );
        let runtime = CommandRuntime::default();
        let error = runtime
            .message(&fake.team("app"), handed())
            .await
            .unwrap_err();
        assert_eq!(error.status, 404, "{ops}");
        let error = runtime
            .conversation(&fake.team("app"), None, 100, 0)
            .await
            .unwrap_err();
        assert_eq!(error.status, 404, "{ops}");
        assert_eq!(fake.read("calls"), "describe\n", "only describe ran: {ops}");
    }
}

#[tokio::test]
async fn the_message_is_handed_over_at_the_top_level_beside_op() {
    let fake = taking_messages();
    CommandRuntime::default()
        .message(&fake.team("app"), handed())
        .await
        .unwrap();
    let asked: Value = serde_json::from_str(&fake.read("last-message.json")).unwrap();
    assert_eq!(asked["op"], "message");
    assert_eq!(asked["signed"]["body"]["to"], "lead");
    assert_eq!(asked["signed"]["signer"], "laptop");
    assert_eq!(asked["definition"]["body"]["org"], "acme");
    assert_eq!(asked["byParticipant"], "owner");
    assert!(
        asked.get("message").is_none(),
        "never under a `message` object: {asked}"
    );
}

#[tokio::test]
async fn the_runtimes_refusal_of_a_message_is_passed_on() {
    let fake = taking_messages();
    fake.answer(
        "message",
        r#"{"error":{"status":400,"message":"signature"}}"#,
        1,
    );
    let error = CommandRuntime::default()
        .message(&fake.team("app"), handed())
        .await
        .unwrap_err();
    assert_eq!((error.status, error.message.as_str()), (400, "signature"));
}

#[tokio::test]
async fn the_feed_is_asked_within_the_contracts_ranges_and_read_when_it_checks_out() {
    let fake = taking_messages();
    let feed = CommandRuntime::default()
        .conversation(&fake.team("app"), Some("c0".into()), 10_000, 60)
        .await
        .unwrap();
    assert_eq!(feed.entries.len(), 1);
    let asked: Value = serde_json::from_str(&fake.read("last-conversation.json")).unwrap();
    assert_eq!(
        asked,
        json!({ "runtime": "agency-runtime/1", "org": "acme", "team": "app", "op": "conversation", "after": "c0", "limit": 500, "waitSeconds": 15 })
    );
}

#[tokio::test]
async fn a_feed_that_does_not_check_out_is_refused_whole_and_says_no_word_of_it() {
    let fake = taking_messages();
    let bad = FEED.replace(
        r#""kind":"delivered""#,
        r#""kind":"reply","text":"a\u001b[2Jb""#,
    );
    fake.answer("conversation", &bad, 0);
    let error = CommandRuntime::default()
        .conversation(&fake.team("app"), None, 100, 0)
        .await
        .unwrap_err();
    assert_eq!(error.status, 503);
    assert_eq!(
        error.message,
        agency_adapters::runtime::MALFORMED_CONVERSATION,
        "no word of the runtime's: not its kinds, ids, agents or text"
    );
    let other_team = FEED.replace(r#""team":"app""#, r#""team":"web""#);
    fake.answer("conversation", &other_team, 0);
    let error = CommandRuntime::default()
        .conversation(&fake.team("app"), None, 100, 0)
        .await
        .unwrap_err();
    assert_eq!(error.status, 503);
}

fn feed_of(entries: usize) -> String {
    let entries: Vec<String> = (0..entries)
        .map(|n| format!(r#"{{"id":"c-{n}","at":"2026-11-29T12:00:04Z","kind":"delivered","member":"owner","participant":"lead","message":"a0b1c2d3e4f5061728394a5b6c7d8e9f"}}"#))
        .collect();
    format!(
        r#"{{"result":{{"org":"acme","team":"app","cursor":"c1","truncated":false,"entries":[{}]}}}}"#,
        entries.join(",")
    )
}

#[tokio::test]
async fn a_feed_is_checked_against_the_limit_the_call_was_made_with() {
    let fake = taking_messages();
    fake.answer("conversation", &feed_of(2), 0);
    let error = CommandRuntime::default()
        .conversation(&fake.team("app"), None, 1, 0)
        .await
        .unwrap_err();
    assert_eq!(error.status, 503, "two entries for a limit of one");
    fake.answer("conversation", &feed_of(501), 0);
    let error = CommandRuntime::default()
        .conversation(&fake.team("app"), None, 10_000, 0)
        .await
        .unwrap_err();
    assert_eq!(
        error.status, 503,
        "a limit above 500 is asked, and checked, as 500"
    );
    fake.answer("conversation", &feed_of(1), 0);
    let feed = CommandRuntime::default()
        .conversation(&fake.team("app"), None, 0, 0)
        .await
        .unwrap();
    assert_eq!(
        feed.entries.len(),
        1,
        "a limit of 0 is asked, and checked, as 1"
    );
    fake.answer("conversation", &feed_of(500), 0);
    let feed = CommandRuntime::default()
        .conversation(&fake.team("app"), None, 10_000, 0)
        .await
        .unwrap();
    assert_eq!(feed.entries.len(), 500);
}
