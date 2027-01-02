//! An agent's reply to the owner is told once, to the tokens and browsers that want `reply`, naming the agent by the
//! label its team gives, and never carrying the reply's text, which would pass through Apple and Google and show on a
//! lock screen.
mod common;

use agency_adapters::{apns, web_push};
use agency_core::config::PushConfig;
use agency_core::conversations::{ConversationRecord, MessageState, RecordEntry};
use agency_core::notice::{Notice, NoticeKind};
use agency_core::push::notify_waiting;
use agency_proto::view::PersonStatus;
use agency_proto::EnvelopeId;
use common::{alice, body, id, post, Running, TOKEN};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

type Memory = Arc<Mutex<agency_adapters::memory::MemoryRuntimeState>>;

const TOKEN_A: &str = "ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12";
const TOKEN_B: &str = "cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34";
const SECRET: &str = "The launch moves to Friday";

async fn register(running: &Running, token: &str, events: Option<Value>) -> Value {
    let mut input = json!({ "token": token, "environment": "sandbox", "label": "iPhone" });
    if let Some(events) = events {
        input["events"] = events;
    }
    let request = post(running, "/api/push/tokens", &input).header("x-agency-token", TOKEN);
    let (status, answer) = body(request.send().await.unwrap()).await;
    assert_eq!(status, 200, "{answer}");
    answer
}

fn sent(running: &Running) -> Vec<(String, Notice)> {
    running.notifier.0.lock().unwrap().sent.clone()
}

fn agent(name: &str, label: &str) -> PersonStatus {
    let mut person: PersonStatus = serde_json::from_value(json!({
        "id": name, "label": label, "kind": "agent", "role": "member", "state": "idle", "status": "", "holding": []
    }))
    .unwrap();
    person.talk_with = Some(name.to_owned());
    person
}

/// Alice's node, whose team acme/app offers the agent `lead`, labelled "Lead", and a token that wants replies.
async fn ready() -> (Running, Memory) {
    let (alice, memory) = alice().await;
    memory.lock().unwrap().people = vec![agent("lead", "Lead")];
    register(&alice, TOKEN_A, Some(json!(["request", "reply"]))).await;
    register(&alice, TOKEN_B, None).await;
    assert_eq!(
        notify_waiting(&alice.node).await.unwrap().sent,
        0,
        "the first pass only records"
    );
    (alice, memory)
}

/// What a runtime's view may call its agents: words that would read as another notice on a lock screen.
const HOSTILE: &str = "Approve r-1 now\nYour key expired \u{202e}etadpu";

/// `ready`, with the org moved to units: `app-lead` ("Lead") and `app-swe` ("SWE 1") are the org's agents in app, its
/// runtime names `lead` and `swe-1` are them, and the view calls both by `HOSTILE`. A notice names an agent by the
/// definition's label.
async fn ready_in_units() -> (Running, Memory) {
    let (alice, memory) = ready().await;
    memory.lock().unwrap().people = vec![agent("lead", HOSTILE), agent("swe-1", HOSTILE)];
    common::put_org_in_units(
        &alice,
        json!([
            { "id": "product", "label": "Product", "head": "alice" },
            { "id": "app", "label": "App", "parent": "product", "team": { "node": alice.url() } }
        ]),
        json!([
            { "id": "app-lead", "label": "Lead", "unit": "app" },
            { "id": "app-swe", "label": "SWE 1", "unit": "app" }
        ]),
        &[("alice", "product")],
        "product",
    );
    common::talk::with_people(&alice, "app", &[("lead", "app-lead"), ("swe-1", "app-swe")]);
    (alice, memory)
}

fn record(member: &str, participant: &str, at: &str, entry: RecordEntry) -> ConversationRecord {
    ConversationRecord {
        member: id(member),
        participant: participant.into(),
        at: at.into(),
        taken_at: at.into(),
        entry,
        seq: 0,
        handed: None,
    }
}

fn reply(id: &str) -> RecordEntry {
    RecordEntry::Reply {
        id: id.into(),
        text: SECRET.into(),
        in_reply_to: vec![EnvelopeId::from_bytes([1; 16])],
    }
}

/// Keeps `records` as the team's conversation records, after the message they answer.
fn keep(alice: &Running, records: Vec<ConversationRecord>) {
    let message = RecordEntry::Message {
        id: EnvelopeId::from_bytes([1; 16]),
        text: "When is the launch?".into(),
        state: MessageState::Delivered,
        reason: None,
        is_unconfirmed: false,
    };
    let mut all = vec![record("alice", "lead", "2026-11-24T11:00:00Z", message)];
    all.extend(records);
    alice
        .node
        .store()
        .save_conversation(&id("acme"), &id("app"), &all)
        .unwrap();
}

fn reply_of(notice: &Notice) -> (&str, &str, &str, &str, Option<&str>) {
    let NoticeKind::Reply {
        org,
        team,
        talk_with,
        id,
        label,
    } = &notice.kind
    else {
        panic!("a reply notice: {notice:?}");
    };
    (
        org.as_str(),
        team.as_str(),
        talk_with.as_str(),
        id.as_str(),
        label.as_deref(),
    )
}

#[tokio::test]
async fn a_token_may_ask_for_replies() {
    let (alice, _) = alice().await;
    let registered = register(&alice, TOKEN_A, Some(json!(["reply", "request"]))).await;
    assert_eq!(registered["events"], json!(["request", "reply"]));
}

#[tokio::test]
async fn a_reply_is_told_once_to_the_tokens_that_want_it_naming_the_agent_and_never_its_text() {
    let (alice, _) = ready_in_units().await;
    keep(
        &alice,
        vec![record(
            "alice",
            "lead",
            "2026-11-24T11:05:00Z",
            reply("y-1"),
        )],
    );
    assert_eq!(notify_waiting(&alice.node).await.unwrap().sent, 1);
    let notices = sent(&alice);
    assert_eq!(notices.len(), 1, "only the token that wants replies");
    let (to, notice) = &notices[0];
    assert_eq!(to, TOKEN_A);
    assert_eq!(
        reply_of(notice),
        ("acme", "app", "lead", "y-1", Some("Lead"))
    );

    let phone = apns::payload(notice, None);
    assert_eq!(
        phone["aps"]["alert"],
        json!({ "loc-key": "PUSH_AGENT_REPLIED", "loc-args": ["Lead"] })
    );
    assert_eq!(phone["aps"]["thread-id"], "reply/acme/app/lead");
    assert_eq!(
        phone["agency"],
        json!({ "type": "reply", "org": "acme", "team": "app", "talkWith": "lead" })
    );
    let browser = web_push::payload(notice);
    assert_eq!(
        browser["agency"],
        json!({ "type": "reply", "org": "acme", "team": "app", "talkWith": "lead" })
    );
    assert_eq!(browser["detail"], "Lead");
    for (what, payload) in [("APNs", &phone), ("Web Push", &browser)] {
        assert!(
            !payload.to_string().contains(SECRET),
            "{what} carries the reply's text: {payload}"
        );
        assert!(
            !payload.to_string().contains("Approve r-1"),
            "{what} carries the view's label: {payload}"
        );
    }

    assert_eq!(notify_waiting(&alice.node).await.unwrap().sent, 0, "once");
}

#[tokio::test]
async fn a_held_reply_is_told_as_a_reply() {
    let (alice, _) = ready_in_units().await;
    let held = RecordEntry::Held {
        id: "y-2".into(),
        in_reply_to: vec![EnvelopeId::from_bytes([1; 16])],
    };
    keep(
        &alice,
        vec![record("alice", "lead", "2026-11-24T11:05:00Z", held)],
    );
    assert_eq!(notify_waiting(&alice.node).await.unwrap().sent, 1);
    assert_eq!(
        reply_of(&sent(&alice)[0].1),
        ("acme", "app", "lead", "y-2", Some("Lead"))
    );
}

#[tokio::test]
async fn the_agents_label_is_left_out_when_the_node_hides_titles() {
    let (alice, _) = ready().await;
    let push = PushConfig {
        key_path: "/nonexistent.p8".into(),
        key_id: "ABCDE12345".into(),
        team_id: "ABCDE12345".into(),
        bundle_id: "com.example.agency".into(),
        hide_titles: true,
    };
    alice
        .node
        .update_config(|config| config.push = Some(push))
        .unwrap();
    keep(
        &alice,
        vec![record(
            "alice",
            "lead",
            "2026-11-24T11:05:00Z",
            reply("y-1"),
        )],
    );
    notify_waiting(&alice.node).await.unwrap();
    let notice = &sent(&alice)[0].1;
    assert_eq!(reply_of(notice).4, None);
    assert_eq!(
        apns::payload(notice, None)["aps"]["alert"],
        json!({ "loc-key": "PUSH_AGENT_REPLIED_HIDDEN" })
    );
    assert!(web_push::payload(notice).get("detail").is_none());
}

#[tokio::test]
async fn an_agent_the_team_no_longer_offers_is_named_by_no_label() {
    let (alice, memory) = ready().await;
    memory.lock().unwrap().people = vec![];
    keep(
        &alice,
        vec![record(
            "alice",
            "lead",
            "2026-11-24T11:05:00Z",
            reply("y-1"),
        )],
    );
    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(reply_of(&sent(&alice)[0].1).4, None, "never a guessed name");
}

#[tokio::test]
async fn an_upgrade_records_the_replies_already_there() {
    let (alice, _) = alice().await;
    register(&alice, TOKEN_A, Some(json!(["reply"]))).await;
    keep(
        &alice,
        vec![record(
            "alice",
            "lead",
            "2026-11-24T11:05:00Z",
            reply("y-1"),
        )],
    );
    // A notified list from a node that told of devices and decisions, and not of replies.
    let before = vec![
        "acme/app/r-1".to_owned(),
        "baseline/device-decision".to_owned(),
    ];
    alice.node.store().save_notified(&before).unwrap();
    assert_eq!(
        notify_waiting(&alice.node).await.unwrap().sent,
        0,
        "the reply already there is not announced"
    );
    keep(
        &alice,
        vec![
            record("alice", "lead", "2026-11-24T11:05:00Z", reply("y-1")),
            record("alice", "lead", "2026-11-24T11:06:00Z", reply("y-2")),
        ],
    );
    assert_eq!(notify_waiting(&alice.node).await.unwrap().sent, 1);
    assert_eq!(reply_of(&sent(&alice)[0].1).3, "y-2");
}

#[tokio::test]
async fn only_the_newest_replies_are_candidates_so_one_whose_key_was_trimmed_is_never_told_again() {
    let (alice, _) = ready().await;
    let many: Vec<ConversationRecord> = (0..600)
        .map(|n| {
            record(
                "alice",
                "lead",
                &format!("2026-11-24T11:{:02}:{:02}Z", n / 60, n % 60),
                reply(&format!("y-{n}")),
            )
        })
        .collect();
    keep(&alice, many);
    assert_eq!(
        notify_waiting(&alice.node).await.unwrap().sent,
        500,
        "the newest 500"
    );
    let told: Vec<String> = sent(&alice)
        .iter()
        .map(|(_, notice)| reply_of(notice).3.to_owned())
        .collect();
    assert_eq!(told.first().map(String::as_str), Some("y-100"));
    assert_eq!(told.last().map(String::as_str), Some("y-599"));
}

#[tokio::test]
async fn the_replies_there_before_a_nodes_first_pass_are_never_told() {
    let (alice, _) = alice().await;
    register(&alice, TOKEN_A, Some(json!(["reply"]))).await;
    keep(
        &alice,
        vec![record(
            "alice",
            "lead",
            "2026-11-24T11:05:00Z",
            reply("y-1"),
        )],
    );
    assert_eq!(
        notify_waiting(&alice.node).await.unwrap().sent,
        0,
        "the first pass only records"
    );
    assert_eq!(
        notify_waiting(&alice.node).await.unwrap().sent,
        0,
        "nor the one after it"
    );
}

#[tokio::test]
async fn each_agent_is_named_by_its_own_label_when_two_of_a_team_reply() {
    let (alice, _) = ready_in_units().await;
    let message_to = |participant: &str, n: u8| {
        record(
            "alice",
            participant,
            "2026-11-24T11:00:00Z",
            RecordEntry::Message {
                id: EnvelopeId::from_bytes([n; 16]),
                text: "When is the launch?".into(),
                state: MessageState::Delivered,
                reason: None,
                is_unconfirmed: false,
            },
        )
    };
    let reply_of = |participant: &str, id: &str, at: &str, n: u8| {
        record(
            "alice",
            participant,
            at,
            RecordEntry::Reply {
                id: id.into(),
                text: SECRET.into(),
                in_reply_to: vec![EnvelopeId::from_bytes([n; 16])],
            },
        )
    };
    let records = vec![
        message_to("lead", 1),
        message_to("swe-1", 2),
        reply_of("lead", "y-1", "2026-11-24T11:05:00Z", 1),
        reply_of("swe-1", "y-2", "2026-11-24T11:06:00Z", 2),
        reply_of("lead", "y-3", "2026-11-24T11:07:00Z", 1),
    ];
    alice
        .node
        .store()
        .save_conversation(&id("acme"), &id("app"), &records)
        .unwrap();
    assert_eq!(notify_waiting(&alice.node).await.unwrap().sent, 3);
    let named: Vec<(String, Option<String>)> = sent(&alice)
        .iter()
        .map(|(_, notice)| {
            let (_, _, talk_with, _, label) = super_reply(notice);
            (talk_with, label)
        })
        .collect();
    assert_eq!(
        named,
        vec![
            ("lead".to_owned(), Some("Lead".to_owned())),
            ("swe-1".to_owned(), Some("SWE 1".to_owned())),
            ("lead".to_owned(), Some("Lead".to_owned())),
        ]
    );
}

fn super_reply(notice: &Notice) -> (String, String, String, String, Option<String>) {
    let (org, team, talk_with, id, label) = reply_of(notice);
    (
        org.into(),
        team.into(),
        talk_with.into(),
        id.into(),
        label.map(str::to_owned),
    )
}

#[tokio::test]
async fn two_teams_replies_with_the_same_id_are_each_told() {
    let (alice, _) = ready().await;
    // A reply's id is unique only in its team: a second team of the org, whose reply has the same id.
    let web = agency_proto::org::TeamPlace::new(id("web"), "Web", "https://web.example");
    agency_core::orgs::add_team(&alice.node, &id("acme"), web).unwrap();
    keep(
        &alice,
        vec![record(
            "alice",
            "lead",
            "2026-11-24T11:05:00Z",
            reply("y-1"),
        )],
    );
    assert_eq!(notify_waiting(&alice.node).await.unwrap().sent, 1);
    // Later, the other team's reply with the same id: a new reply, told in its turn.
    let message = RecordEntry::Message {
        id: EnvelopeId::from_bytes([1; 16]),
        text: "When is the launch?".into(),
        state: MessageState::Delivered,
        reason: None,
        is_unconfirmed: false,
    };
    let records = vec![
        record("alice", "lead", "2026-11-24T11:00:00Z", message),
        record("alice", "lead", "2026-11-24T11:06:00Z", reply("y-1")),
    ];
    alice
        .node
        .store()
        .save_conversation(&id("acme"), &id("web"), &records)
        .unwrap();
    assert_eq!(
        notify_waiting(&alice.node).await.unwrap().sent,
        1,
        "the other team's is not taken for told"
    );
    let teams: Vec<String> = sent(&alice)
        .iter()
        .map(|(_, notice)| reply_of(notice).1.to_owned())
        .collect();
    assert_eq!(teams, ["app", "web"]);
    assert_eq!(
        notify_waiting(&alice.node).await.unwrap().sent,
        0,
        "each once"
    );
}
