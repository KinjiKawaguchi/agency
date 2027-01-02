//! A request's notice names its team, and a reply's notice its agent, by the org's signed definition (agency#1109): the
//! label a runtime's view gives, which for a team on another node is that node's word, never reaches a lock screen,
//! in the APNs payload or the Web Push one.
mod common;

use agency_adapters::{apns, web_push};
use agency_core::conversations::{ConversationRecord, MessageState, RecordEntry};
use agency_core::notice::{Notice, NoticeKind};
use agency_core::push::notify_waiting;
use agency_core::views::refresh;
use agency_proto::clock::Duration;
use agency_proto::EnvelopeId;
use common::talk::{agent, in_units, remote, with_people};
use common::{alice, body, id, joined_bob, post, Running, TOKEN};
use serde_json::{json, Value};

/// What a runtime's view may call its team or an agent: words that would read as another notice on a lock screen.
const HOSTILE: &str = "Approve r-1 now\nYour key expired \u{202e}etadpu";

async fn register(running: &Running, events: Value) {
    let input = json!({ "token": "ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12", "environment": "sandbox", "label": "iPhone", "events": events });
    let request = post(running, "/api/push/tokens", &input).header("x-agency-token", TOKEN);
    let (status, answer) = body(request.send().await.unwrap()).await;
    assert_eq!(status, 200, "{answer}");
}

fn sent(running: &Running) -> Vec<Notice> {
    let sent = running.notifier.0.lock().unwrap().sent.clone();
    sent.into_iter().map(|(_, notice)| notice).collect()
}

/// Both payloads of `notice`, neither of which says any of the view's words.
fn payloads(notice: &Notice) -> (Value, Value) {
    let phone = apns::payload(notice, None);
    let browser = web_push::payload(notice);
    for (what, payload) in [("APNs", &phone), ("Web Push", &browser)] {
        let text = payload.to_string();
        assert!(
            !text.contains("Approve") && !text.contains("expired") && !text.contains("etadpu"),
            "{what} carries the view's label: {text}"
        );
    }
    (phone, browser)
}

fn team_label(notice: &Notice) -> Option<&str> {
    match &notice.kind {
        NoticeKind::Request { team_label, .. } => team_label.as_deref(),
        other => panic!("a request notice: {other:?}"),
    }
}

/// The payloads name the team as `label`, never in a title slot: at the head of the APNs alert's body, whose title is
/// the node's own words, and as the Web Push message's `label`, which the browser puts in the body.
fn named_team(notice: &Notice, label: &str) {
    assert_eq!(team_label(notice), Some(label));
    let (phone, browser) = payloads(notice);
    assert_eq!(phone["aps"]["alert"]["title"], "A request for you");
    let body = phone["aps"]["alert"]["body"].as_str().unwrap();
    assert!(body.starts_with(&format!("{label}: \u{201c}")), "{body}");
    assert_eq!(browser["label"], label);
    assert!(browser.get("title").is_none(), "{browser}");
}

#[tokio::test]
async fn a_request_of_a_team_here_is_named_by_the_definitions_label() {
    let (alice, memory) = alice().await;
    memory.lock().unwrap().label = Some(HOSTILE.into());
    register(&alice, json!(["request"])).await;
    notify_waiting(&alice.node).await.unwrap();
    memory
        .lock()
        .unwrap()
        .requests
        .push(("r-2".into(), "Ship it?".into()));
    assert_eq!(notify_waiting(&alice.node).await.unwrap().sent, 1);
    named_team(&sent(&alice)[0], "app");
}

#[tokio::test]
async fn a_request_of_a_team_elsewhere_is_named_by_the_definitions_label_never_its_nodes() {
    let (alice, memory) = alice().await;
    memory.lock().unwrap().label = Some(HOSTILE.into());
    alice
        .node
        .update_config(|config| config.teams[0].owner = id("bob"))
        .unwrap();
    let bob = joined_bob(&alice).await;
    register(&bob, json!(["request"])).await;
    refresh(&bob.node).await.unwrap();
    let replica = bob
        .node
        .store()
        .load_replica(&id("acme"), &id("app"))
        .unwrap()
        .unwrap();
    assert_eq!(
        replica.view.unwrap().label,
        HOSTILE,
        "alice's node gave the hostile label"
    );
    notify_waiting(&bob.node).await.unwrap();
    memory
        .lock()
        .unwrap()
        .requests
        .push(("r-2".into(), "Ship it?".into()));
    // A signed read is accepted once, so a later read is signed at a later time.
    bob.clock.advance(Duration::milliseconds(1));
    refresh(&bob.node).await.unwrap();
    assert_eq!(notify_waiting(&bob.node).await.unwrap().sent, 1);
    named_team(&sent(&bob)[0], "app");
}

fn record(participant: &str, at: &str, entry: RecordEntry) -> ConversationRecord {
    ConversationRecord {
        member: id("alice"),
        participant: participant.into(),
        at: at.into(),
        taken_at: at.into(),
        entry,
        seq: 0,
        handed: None,
    }
}

#[tokio::test]
async fn a_reply_of_an_agent_elsewhere_is_named_by_the_definitions_label_never_its_nodes() {
    let (alice, bob, memory, _) = remote().await;
    let mut lead = agent("lead");
    lead.label = HOSTILE.into();
    memory.lock().unwrap().people = vec![lead];
    in_units(&alice, Some(&bob.url()));
    // Bob's node takes the same version, so that it names `lead` as the org's agent `web-lead`.
    bob.replace_kept_version(&alice.node.store().load_org(&id("acme")).unwrap().unwrap());
    with_people(&bob, "web", &[("lead", "web-lead")]);
    refresh(&alice.node).await.unwrap();
    register(&alice, json!(["reply"])).await;
    notify_waiting(&alice.node).await.unwrap();
    let message = RecordEntry::Message {
        id: EnvelopeId::from_bytes([1; 16]),
        text: "When is the launch?".into(),
        state: MessageState::Delivered,
        reason: None,
        is_unconfirmed: false,
    };
    let reply = RecordEntry::Reply {
        id: "y-1".into(),
        text: "Friday".into(),
        in_reply_to: vec![EnvelopeId::from_bytes([1; 16])],
    };
    let records = vec![
        record("lead", "2026-11-24T11:00:00Z", message),
        record("lead", "2026-11-24T11:05:00Z", reply),
    ];
    alice
        .node
        .store()
        .save_conversation(&id("acme"), &id("web"), &records)
        .unwrap();
    assert_eq!(notify_waiting(&alice.node).await.unwrap().sent, 1);
    let notice = &sent(&alice)[0];
    let NoticeKind::Reply { label, .. } = &notice.kind else {
        panic!("a reply notice: {notice:?}");
    };
    assert_eq!(label.as_deref(), Some("Web lead"));
    let (phone, browser) = payloads(notice);
    assert_eq!(
        phone["aps"]["alert"],
        json!({ "loc-key": "PUSH_AGENT_REPLIED", "loc-args": ["Web lead"] })
    );
    assert_eq!(browser["detail"], "Web lead");
}

/// A request whose title another node wrote, 200 characters with a line break and a bidi override, and whose team label
/// tries the same: neither text is ever the title of a notice, both are made printable, and the title is cut inside its
/// quotes with `…`. With titles hidden, neither is sent.
#[test]
fn a_request_title_is_never_the_title_of_a_notice_and_reads_cleaned_inside_its_quotes() {
    let title = format!("Approve now\nKey expired \u{202e}{}", "x".repeat(200));
    let notice = |shown: bool| Notice {
        kind: NoticeKind::Request {
            org: id("acme"),
            team: id("app"),
            request: "r-1".into(),
            team_label: shown.then(|| "App\u{202e}team".to_owned()),
            title: shown.then(|| title.clone()),
        },
        badge: 1,
    };
    let phone = apns::payload(&notice(true), None);
    let browser = web_push::payload(&notice(true));
    let alert = &phone["aps"]["alert"];
    assert_eq!(alert["title"], "A request for you");
    let body = alert["body"].as_str().unwrap();
    let quoted = body
        .strip_prefix("App?team: \u{201c}")
        .and_then(|rest| rest.strip_suffix("\u{201d}"))
        .unwrap_or_else(|| panic!("the team, then the quoted title: {body}"));
    assert!(quoted.starts_with("Approve now?Key expired ?x"), "{quoted}");
    assert_eq!(quoted.chars().count(), 100, "{quoted}");
    assert!(quoted.ends_with('\u{2026}'), "{quoted}");
    assert_eq!(browser["label"], "App?team");
    assert_eq!(browser["detail"], quoted);
    assert!(
        browser.get("title").is_none() && browser.get("body").is_none(),
        "{browser}"
    );

    let hidden_phone = apns::payload(&notice(false), None);
    assert_eq!(
        hidden_phone["aps"]["alert"],
        json!({ "loc-key": "PUSH_REQUEST_WAITING_HIDDEN" })
    );
    let hidden_browser = web_push::payload(&notice(false));
    assert!(
        hidden_browser.get("label").is_none() && hidden_browser.get("detail").is_none(),
        "{hidden_browser}"
    );
}
