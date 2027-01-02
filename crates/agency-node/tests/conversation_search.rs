//! The search of the account's conversations (`POST /api/conversations/search`): the agents whose name, team or kept
//! entries hold the words, each with the newest entry that does; the comparison is the lowercase of Unicode and nothing
//! else; a bad body is refused without the words in the answer; a guest searches nothing.
mod common;

use agency_core::conversations::{store, ConversationRecord, MessageState, RecordEntry};
use agency_proto::EnvelopeId;
use common::talk::{agent, ready};
use common::{body, id, post, Running, TOKEN};
use reqwest::StatusCode;
use serde_json::{json, Value};

const SEARCH: &str = "/api/conversations/search";

fn record(participant: &str, at: &str, entry: RecordEntry) -> ConversationRecord {
    ConversationRecord {
        member: id("alice"),
        participant: participant.into(),
        at: at.into(),
        taken_at: "2026-11-24T12:00:01Z".into(),
        entry,
        seq: 0,
        handed: None,
    }
}

fn reply(name: &str, text: &str) -> RecordEntry {
    RecordEntry::Reply {
        id: name.into(),
        text: text.into(),
        in_reply_to: vec![],
    }
}

fn message(number: u8, text: &str) -> RecordEntry {
    RecordEntry::Message {
        id: EnvelopeId::from_bytes([number; 16]),
        text: text.into(),
        state: MessageState::Delivered,
        reason: None,
        is_unconfirmed: false,
    }
}

/// Keeps `entries` as the conversations, a second apart from 12:00:10: each is the agent's and the entry.
fn keep(alice: &Running, entries: Vec<(&str, RecordEntry)>) {
    let records = entries
        .into_iter()
        .enumerate()
        .map(|(index, (participant, entry))| {
            record(
                participant,
                &format!("2026-11-24T12:00:{:02}Z", index + 10),
                entry,
            )
        })
        .collect();
    store(&alice.node, &id("acme"), &id("app"), records).unwrap();
}

async fn search(alice: &Running, query: &str) -> (StatusCode, Value) {
    send(alice, &json!({ "q": query })).await
}

async fn send(alice: &Running, input: &Value) -> (StatusCode, Value) {
    body(
        post(alice, SEARCH, input)
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await
}

fn names(answer: &Value) -> Vec<&str> {
    answer["agents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|agent| agent["talkWith"].as_str().unwrap())
        .collect()
}

async fn two_agents() -> Running {
    let (alice, memory, _) = ready().await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("reviewer")];
    alice
}

#[tokio::test]
async fn an_agent_whose_name_holds_the_words_is_found_with_no_hit() {
    let alice = two_agents().await;
    keep(&alice, vec![("lead", reply("r-1", "Nothing about it."))]);
    let (status, answer) = search(&alice, "REVIEW").await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(names(&answer), ["reviewer"]);
    assert!(answer["agents"][0].get("hit").is_none(), "{answer}");
}

#[tokio::test]
async fn a_team_whose_name_holds_the_words_gives_all_its_agents() {
    let alice = two_agents().await;
    let (_, answer) = search(&alice, "app").await;
    let mut found = names(&answer);
    found.sort_unstable();
    assert_eq!(found, ["lead", "reviewer"], "{answer}");
}

#[tokio::test]
async fn an_agent_is_given_the_newest_entry_that_holds_the_words_in_any_case() {
    let alice = two_agents().await;
    keep(
        &alice,
        vec![
            ("lead", message(1, "Is the deploy ready?")),
            (
                "lead",
                reply("r-2", "The Deploy is done.\nTwo notes follow."),
            ),
            ("lead", reply("r-3", "Unrelated.")),
        ],
    );
    let (_, answer) = search(&alice, "deploy").await;
    assert_eq!(names(&answer), ["lead"], "{answer}");
    let hit = &answer["agents"][0]["hit"];
    assert_eq!(hit["id"], "r-2");
    assert_eq!(hit["kind"], "reply");
    assert_eq!(hit["at"], "2026-11-24T12:00:11Z");
    assert_eq!(hit["text"], "The Deploy is done.");
}

#[tokio::test]
async fn a_message_of_the_account_is_found_and_is_the_hit_when_it_is_the_newest() {
    let alice = two_agents().await;
    keep(
        &alice,
        vec![
            ("lead", reply("r-1", "The migration is done.")),
            ("lead", message(2, "Please run the migration again.")),
        ],
    );
    let (_, answer) = search(&alice, "migration").await;
    let hit = &answer["agents"][0]["hit"];
    assert_eq!(hit["kind"], "message");
    assert_eq!(hit["id"], EnvelopeId::from_bytes([2; 16]).as_str());
}

#[tokio::test]
async fn a_held_reply_has_no_words_to_match_and_a_search_with_no_match_gives_no_agent() {
    let alice = two_agents().await;
    let held = RecordEntry::Held {
        id: "h-1".into(),
        in_reply_to: vec![],
    };
    keep(&alice, vec![("lead", held)]);
    let (status, answer) = search(&alice, "secret").await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["agents"], json!([]));
    assert_eq!(answer["unavailable"], json!([]));
}

#[tokio::test]
async fn only_the_lowercase_of_unicode_is_applied_no_width_or_kana_folding() {
    let alice = two_agents().await;
    keep(
        &alice,
        vec![
            ("lead", reply("r-1", "ｆｕｌｌ width and ひらがな and ÄÖ")),
            ("reviewer", reply("r-2", "half width")),
        ],
    );
    for (query, expected) in [
        ("full", Vec::<&str>::new()),
        ("ｆｕｌｌ", vec!["lead"]),
        ("ヒラガナ", vec![]),
        ("ひらがな", vec!["lead"]),
        ("äö", vec!["lead"]),
        ("HALF", vec!["reviewer"]),
    ] {
        let (_, answer) = search(&alice, query).await;
        assert_eq!(names(&answer), expected, "{query}: {answer}");
    }
}

#[tokio::test]
async fn an_entry_whose_time_cannot_be_read_is_passed_over_for_an_older_one() {
    let alice = two_agents().await;
    let records = vec![
        record("lead", "2026-11-24T12:00:10Z", reply("r-1", "the plan, v1")),
        record("lead", "not a time", reply("r-2", "the plan, v2")),
    ];
    store(&alice.node, &id("acme"), &id("app"), records).unwrap();
    let (_, answer) = search(&alice, "plan").await;
    assert_eq!(answer["agents"][0]["hit"]["id"], "r-1", "{answer}");
}

#[tokio::test]
async fn a_long_line_is_given_cut_around_the_match() {
    let alice = two_agents().await;
    let long = format!("{} needle {}", "a".repeat(250), "b".repeat(250));
    keep(&alice, vec![("lead", reply("r-1", &long))]);
    let (_, answer) = search(&alice, "needle").await;
    let text = answer["agents"][0]["hit"]["text"].as_str().unwrap();
    assert_eq!(text.chars().count(), 160, "{text}");
    assert!(text.starts_with('…') && text.ends_with('…') && text.contains("needle"));
}

#[tokio::test]
async fn the_list_never_carries_a_hit() {
    let alice = two_agents().await;
    keep(&alice, vec![("lead", reply("r-1", "hello"))]);
    let (status, list) = body(
        common::get(&alice, "/api/conversations")
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert!(
        list["agents"]
            .as_array()
            .unwrap()
            .iter()
            .all(|agent| agent.get("hit").is_none()),
        "{list}"
    );
}

#[tokio::test]
async fn a_body_that_is_not_one_query_is_refused_and_the_words_are_not_in_the_answer() {
    let alice = two_agents().await;
    let long = "needle ".repeat(20);
    for input in [
        json!({}),
        json!({ "q": "" }),
        json!({ "q": " \t\n " }),
        json!({ "q": long }),
        json!({ "q": 5 }),
        json!({ "q": "needle", "team": "app" }),
        json!("needle"),
    ] {
        let (status, answer) = send(&alice, &input).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{input}: {answer}");
        assert!(!answer.to_string().contains("needle"), "{answer}");
    }
    let hundred = "n".repeat(100);
    assert_eq!(search(&alice, &hundred).await.0, StatusCode::OK);
    assert_eq!(
        search(&alice, &format!("{hundred}n")).await.0,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn a_guest_searches_nothing_and_a_search_needs_the_write_token() {
    use common::guests::{call, with_guest, CAROL};
    let (alice, _) = with_guest().await;
    let (status, _) = call(
        &alice,
        reqwest::Method::POST,
        SEARCH,
        CAROL,
        Some(json!({ "q": "needle" })),
    )
    .await;
    assert_eq!(status, 403);
    let (status, _) = body(
        post(&alice, SEARCH, &json!({ "q": "needle" }))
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
