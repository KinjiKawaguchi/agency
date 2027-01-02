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
async fn a_runtime_that_ran_and_gave_no_answer_may_have_the_message() {
    let busy = r#"{"error":{"status":503,"message":"the harness is busy"}}"#;
    for (answer, code, may_have_it) in [
        ("", 1, true),
        ("not json", 0, true),
        (r#"{"result":7}"#, 0, true),
        (busy, 1, false),
    ] {
        let fake = taking_messages();
        fake.answer("message", answer, code);
        let error = CommandRuntime::default()
            .message(&fake.team("app"), handed())
            .await
            .unwrap_err();
        assert_eq!(error.status, 503);
        assert_eq!(error.may_have_acted(), may_have_it, "{error:?}");
    }
    let mut team = taking_messages().team("app");
    team.runtime.command = vec!["/nonexistent".into()];
    let error = CommandRuntime::default().message(&team, handed()).await;
    assert!(!error.unwrap_err().may_have_acted(), "it never ran");
}

/// The runtime is asked what it takes before it is given a message: a failure of that question is none of the message.
#[tokio::test]
async fn a_runtime_that_did_not_say_what_it_takes_was_not_given_the_message() {
    for answer in ["", "not json"] {
        let fake = taking_messages();
        fake.answer("describe", answer, 0);
        let error = CommandRuntime::default()
            .message(&fake.team("app"), handed())
            .await
            .unwrap_err();
        assert_eq!(error.status, 503);
        assert!(!error.may_have_acted(), "{error:?}");
        assert!(!fake.read("calls").contains("message"));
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

/// Describes again for a call that wants an op the kept description lacks once it is a second old, and for any call
/// once it is five seconds old.
fn describing_again_soon() -> CommandRuntime {
    CommandRuntime::default().describing_again(agency_adapters::runtime::DescribeAgain {
        kept_for: std::time::Duration::from_secs(5),
        lacking_after: std::time::Duration::from_millis(1000),
    })
}

#[tokio::test]
async fn a_runtime_that_starts_taking_messages_is_described_again_and_given_the_message() {
    let fake = Fake::new();
    let runtime = describing_again_soon();
    let team = fake.team("app");
    assert_eq!(
        runtime.message(&team, handed()).await.unwrap_err().status,
        404
    );
    // The operator turns the messages on while the node runs.
    fake.answer("describe", BOTH, 0);
    fake.answer("message", r#"{"result":{}}"#, 0);
    assert_eq!(
        runtime.message(&team, handed()).await.unwrap_err().status,
        404,
        "within a second of the last describe, what is kept is used"
    );
    assert_eq!(fake.started("describe"), 1);
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    runtime.message(&team, handed()).await.unwrap();
    assert_eq!(fake.started("describe"), 2);
    assert_eq!(fake.started("message"), 1, "the message is handed over");
}

#[tokio::test]
async fn a_runtime_that_takes_no_messages_is_described_at_most_once_a_second_however_often_it_is_asked(
) {
    let fake = Fake::new();
    let runtime = describing_again_soon();
    let team = fake.team("app");
    // Kept from here on: calls that come before any description is kept each describe, as they always have.
    assert_eq!(
        runtime
            .conversation(&team, None, 100, 0)
            .await
            .unwrap_err()
            .status,
        404
    );
    let started = std::time::Instant::now();
    while started.elapsed() < std::time::Duration::from_millis(2500) {
        let calls = (0..4).map(|_| runtime.conversation(&team, None, 100, 0));
        for answer in futures_util::future::join_all(calls).await {
            assert_eq!(answer.unwrap_err().status, 404);
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let describes = fake.started("describe");
    assert!(
        (2..=4).contains(&describes),
        "{describes} describes, the first and at most one a second for 2.5 seconds"
    );
    assert_eq!(fake.started("conversation"), 0, "never run");
}

#[tokio::test]
async fn a_kept_description_is_asked_again_once_it_is_kept_for_old_even_when_nothing_lacks() {
    let fake = taking_messages();
    let runtime =
        CommandRuntime::default().describing_again(agency_adapters::runtime::DescribeAgain {
            kept_for: std::time::Duration::from_millis(1000),
            lacking_after: std::time::Duration::from_secs(60),
        });
    let team = fake.team("app");
    runtime.message(&team, handed()).await.unwrap();
    // The operator turns the messages off: once what is kept is old, the node no longer hands them over.
    fake.answer(
        "describe",
        r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide"],"label":"App"}}"#,
        0,
    );
    runtime.message(&team, handed()).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    assert_eq!(
        runtime.message(&team, handed()).await.unwrap_err().status,
        404
    );
    assert_eq!(fake.started("describe"), 2);
    assert_eq!(fake.started("message"), 2);
}

#[tokio::test]
async fn a_describe_asked_again_that_fails_leaves_the_kept_description_in_use() {
    let fake = taking_messages();
    let runtime =
        CommandRuntime::default().describing_again(agency_adapters::runtime::DescribeAgain {
            kept_for: std::time::Duration::from_millis(1000),
            lacking_after: std::time::Duration::from_millis(1000),
        });
    let team = fake.team("app");
    runtime.message(&team, handed()).await.unwrap();
    fake.answer("describe", "not json", 1);
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    runtime.message(&team, handed()).await.unwrap();
    runtime.message(&team, handed()).await.unwrap();
    assert_eq!(
        fake.started("describe"),
        2,
        "asked again once, not on each call"
    );
    assert_eq!(fake.started("message"), 3);
}

#[tokio::test]
async fn a_runtime_described_again_that_no_longer_speaks_the_version_is_not_run_again_from_what_was_kept(
) {
    let fake = taking_messages();
    let runtime =
        CommandRuntime::default().describing_again(agency_adapters::runtime::DescribeAgain {
            kept_for: std::time::Duration::from_millis(1000),
            lacking_after: std::time::Duration::from_secs(60),
        });
    let team = fake.team("app");
    runtime.message(&team, handed()).await.unwrap();
    fake.answer(
        "describe",
        r#"{"result":{"runtimes":["agency-runtime/2"],"ops":["describe","view","decide","message","conversation"],"label":"App"}}"#,
        0,
    );
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    for _ in 0..2 {
        assert_eq!(
            runtime.message(&team, handed()).await.unwrap_err().status,
            503
        );
    }
    assert_eq!(
        fake.started("message"),
        1,
        "run only while it spoke agency-runtime/1"
    );
    assert_eq!(
        fake.started("describe"),
        3,
        "nothing kept, so each call asks"
    );
}
