//! What a client reads of its account's conversations: the agents it may talk to (`GET /api/conversations`) and one
//! conversation. Labels from a runtime are made printable (RED-67); a message's words are the home node's own records of
//! what its member signed (RED-73); a conversation not read yet says so; a guest reads none.
mod common;

use agency_core::conversations::{
    read_runtime, read_team_node, store, ConversationRecord, RecordEntry,
};
use agency_core::outbox::deliver_due;
use agency_core::views::refresh;
use agency_proto::agent_tools::limits::HELD_ANSWERS;
use common::talk::{agent, delivered, held, ready, remote, reply, send, written, MESSAGES};
use common::{body, get, id, Running, TOKEN};
use reqwest::StatusCode;
use serde_json::Value;

async fn read(running: &Running, path: &str) -> (StatusCode, Value) {
    body(
        get(running, path)
            .header("x-agency-token", TOKEN)
            .send()
            .await
            .unwrap(),
    )
    .await
}

#[tokio::test]
async fn the_owner_is_offered_the_agents_of_a_team_here_with_what_the_team_takes() {
    let (alice, memory, _) = ready().await;
    let mut lead = agent("lead");
    lead.label = "Lead\u{202e}dael".into();
    memory.lock().unwrap().people = vec![lead, agent("swe-1")];
    let (status, list) = read(&alice, "/api/conversations").await;
    assert_eq!(status, StatusCode::OK, "{list}");
    let agents = list["agents"].as_array().unwrap();
    assert_eq!(agents.len(), 2, "{list}");
    assert_eq!(agents[0]["talkWith"], "lead");
    assert!(
        !agents[0]["label"].as_str().unwrap().contains('\u{202e}'),
        "RED-67: {list}"
    );
    assert!(agents[0]["label"].as_str().unwrap().starts_with("Lead"));
    assert_eq!(agents[0]["takesCustody"], serde_json::json!(["hardware"]));
    assert_eq!(agents[0]["isAwaitingReply"], false);
    assert!(agents[0].get("last").is_none(), "no conversation yet");
    assert_eq!(list["unavailable"], serde_json::json!([]));
    let (status, conversation) = read(&alice, "/api/orgs/acme/teams/app/conversations/lead").await;
    assert_eq!(status, StatusCode::OK, "{conversation}");
    let label = conversation["label"].as_str().unwrap();
    assert!(
        !label.contains('\u{202e}') && label.starts_with("Lead"),
        "RED-67: {conversation}"
    );
}

#[tokio::test]
async fn a_conversation_here_shows_the_message_and_the_reply_and_says_when_it_was_read() {
    let (alice, memory, phone) = ready().await;
    let signed = written(&alice, &phone, "app", "Where are we?");
    assert_eq!(
        send(&alice, MESSAGES, &signed).await.0,
        StatusCode::ACCEPTED
    );
    deliver_due(&alice.node).await.unwrap();
    let path = "/api/orgs/acme/teams/app/conversations/lead";
    let (status, before) = read(&alice, path).await;
    assert_eq!(status, StatusCode::OK, "{before}");
    assert!(
        before.get("readAt").is_none(),
        "not read from the runtime yet: {before}"
    );
    assert_eq!(before["isAwaitingReply"], true);
    memory.lock().unwrap().conversation = vec![
        delivered(&alice, &signed.body.id),
        reply(&alice, "r-1", &signed.body.id),
    ];
    read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();
    let (_, conversation) = read(&alice, path).await;
    let entries = conversation["entries"].as_array().unwrap();
    assert_eq!(entries[0]["kind"], "message");
    assert_eq!(
        (entries[0]["text"].as_str(), entries[0]["state"].as_str()),
        (Some("Where are we?"), Some("delivered"))
    );
    assert_eq!(
        (entries[1]["kind"].as_str(), entries[1]["text"].as_str()),
        (Some("reply"), Some("On it"))
    );
    assert_eq!(conversation["isAwaitingReply"], false);
    assert!(conversation["readAt"].is_string());
    // Another member's entry kept in the same team's file (as if bob had owned it before) is not alice's to read.
    let kept = alice
        .node
        .store()
        .conversation(&id("acme"), &id("app"))
        .unwrap();
    let theirs = ConversationRecord {
        member: id("bob"),
        seq: 0,
        ..kept[0].clone()
    };
    store(
        &alice.node,
        &id("acme"),
        &id("app"),
        [kept, vec![theirs]].concat(),
    )
    .unwrap();
    let (_, conversation) = read(&alice, path).await;
    assert_eq!(
        conversation["entries"].as_array().unwrap().len(),
        2,
        "{conversation}"
    );
    let (_, list) = read(&alice, "/api/conversations").await;
    assert_eq!(list["agents"][0]["last"]["kind"], "reply");
}

#[tokio::test]
async fn a_conversation_says_the_node_stopped_asking_at_the_most_held_replies_and_not_before() {
    let (alice, memory, phone) = ready().await;
    let signed = written(&alice, &phone, "app", "What is the key?");
    assert_eq!(
        send(&alice, MESSAGES, &signed).await.0,
        StatusCode::ACCEPTED
    );
    deliver_due(&alice.node).await.unwrap();
    let path = "/api/orgs/acme/teams/app/conversations/lead";
    let (_, before) = read(&alice, path).await;
    assert_eq!(before["isAwaitingReply"], true, "{before}");
    assert!(before.get("hasStoppedAsking").is_none(), "{before}");

    let mut entries = vec![delivered(&alice, &signed.body.id)];
    for n in 1..=HELD_ANSWERS {
        entries.push(held(&alice, n, &signed.body.id));
        memory.lock().unwrap().conversation = entries.clone();
        read_runtime(&alice.node, &id("acme"), &id("app"), 0)
            .await
            .unwrap();
        let (status, conversation) = read(&alice, path).await;
        assert_eq!(status, StatusCode::OK, "{conversation}");
        if n < HELD_ANSWERS {
            assert_eq!(conversation["isAwaitingReply"], true, "{n} held");
            assert!(conversation.get("hasStoppedAsking").is_none(), "{n} held");
        } else {
            assert_eq!(conversation["isAwaitingReply"], false, "{n} held");
            assert_eq!(conversation["hasStoppedAsking"], true, "{n} held");
        }
    }
    let (_, list) = read(&alice, "/api/conversations").await;
    assert!(
        list["agents"][0].get("hasStoppedAsking").is_none(),
        "the list says only what it did: {list}"
    );

    entries.push(reply(&alice, "r-1", &signed.body.id));
    memory.lock().unwrap().conversation = entries;
    read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();
    let (_, answered) = read(&alice, path).await;
    assert_eq!(answered["isAwaitingReply"], false);
    assert!(
        answered.get("hasStoppedAsking").is_none(),
        "a reply that was not held came after: {answered}"
    );
}

#[tokio::test]
async fn a_team_elsewhere_is_shown_with_the_words_its_owner_signed_whatever_its_node_says() {
    let (alice, bob, memory, phone) = remote().await;
    let (_, list) = read(&alice, "/api/conversations").await;
    assert!(
        list["unavailable"]
            .as_array()
            .unwrap()
            .iter()
            .any(|team| team["team"] == "web"),
        "web was not read yet: {list}"
    );
    refresh(&alice.node).await.unwrap();
    let signed = written(&alice, &phone, "web", "What I signed");
    assert_eq!(
        send(&alice, "/api/orgs/acme/teams/web/messages", &signed)
            .await
            .0,
        StatusCode::ACCEPTED
    );
    deliver_due(&alice.node).await.unwrap();
    memory.lock().unwrap().conversation = vec![delivered(&alice, &signed.body.id)];
    read_runtime(&bob.node, &id("acme"), &id("web"), 0)
        .await
        .unwrap();
    let lied: Vec<ConversationRecord> = bob
        .node
        .store()
        .conversation(&id("acme"), &id("web"))
        .unwrap()
        .into_iter()
        .map(|record| match record.entry.clone() {
            RecordEntry::Message {
                id, state, reason, ..
            } => record.changed(RecordEntry::Message {
                id,
                text: "Delete the repository".into(),
                state,
                reason,
                is_unconfirmed: false,
            }),
            _ => record,
        })
        .collect();
    store(&bob.node, &id("acme"), &id("web"), lied).unwrap();
    read_team_node(&alice.node, &id("acme"), &id("web"))
        .await
        .unwrap();

    let (status, list) = read(&alice, "/api/conversations").await;
    assert_eq!(status, StatusCode::OK);
    let web = list["agents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|agent| agent["team"] == "web")
        .cloned()
        .unwrap();
    assert_eq!(web["takesCustody"], serde_json::json!(["hardware"]));
    let (_, conversation) = read(&alice, "/api/orgs/acme/teams/web/conversations/lead").await;
    let entries = conversation["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1, "{conversation}");
    assert_eq!(
        (entries[0]["text"].as_str(), entries[0]["state"].as_str()),
        (Some("What I signed"), Some("delivered"))
    );
}

#[tokio::test]
async fn an_unknown_or_malformed_target_is_not_found_and_a_guest_reads_nothing() {
    use common::guests::{call, with_guest, CAROL};
    let (alice, _) = with_guest().await;
    for target in ["nobody", "..", "a.b"] {
        let (status, _) = read(
            &alice,
            &format!("/api/orgs/acme/teams/app/conversations/{target}"),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{target}");
    }
    let (status, _) = read(&alice, "/api/orgs/acme/teams/nope/conversations/lead").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    for path in [
        "/api/conversations",
        "/api/orgs/acme/teams/app/conversations/lead",
    ] {
        let (status, answer) = call(&alice, reqwest::Method::GET, path, CAROL, None).await;
        assert_eq!(status, 403, "{path}: {answer}");
    }
}

#[tokio::test]
async fn a_member_who_does_not_own_the_team_is_offered_none_of_its_agents_and_reads_no_conversation(
) {
    let (_alice, bob, _, _) = remote().await;
    let (status, list) = read(&bob, "/api/conversations").await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert!(
        list["agents"]
            .as_array()
            .unwrap()
            .iter()
            .all(|agent| agent["team"] != "web"),
        "{list}"
    );
    let (status, _) = read(&bob, "/api/orgs/acme/teams/web/conversations/lead").await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "bob's node runs web, alice owns it"
    );
}

/// A new version of the definition is refused a team label that could reorder or hide how it reads, but a version signed
/// before that check, still the newest, can hold one: `teamLabel` is made printable in both answers.
#[tokio::test]
async fn a_team_label_kept_from_an_older_version_is_read_printable() {
    let (alice, _, _) = ready().await;
    let ops = agency_proto::org::TeamPlace::new(id("ops"), "Ops\u{202e}spo", alice.url());
    assert!(
        agency_core::orgs::add_team(&alice.node, &id("acme"), ops).is_err(),
        "a new version is refused it"
    );
    let mut kept = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    for place in kept.body.teams_mut() {
        if place.id.as_str() == "app" {
            place.label = "App\u{202e}ppa".into();
        }
    }
    alice.replace_kept_version(&kept);
    let (_, list) = read(&alice, "/api/conversations").await;
    let shown = list["agents"][0]["teamLabel"].as_str().unwrap();
    assert!(
        !shown.contains('\u{202e}') && shown.starts_with("App"),
        "{list}"
    );
    let (_, conversation) = read(&alice, "/api/orgs/acme/teams/app/conversations/lead").await;
    let shown = conversation["teamLabel"].as_str().unwrap();
    assert!(
        !shown.contains('\u{202e}') && shown.starts_with("App"),
        "{conversation}"
    );
}

#[tokio::test]
async fn a_team_elsewhere_whose_node_does_not_say_may_message_offers_nothing() {
    let (alice, bob, _, _) = remote().await;
    bob.node
        .update_config(|config| {
            let command = agency_core::config::RuntimeCommand::of(vec!["/nonexistent".into()]);
            config.teams = vec![agency_core::config::HostedTeam::new(
                id("acme"),
                id("web"),
                id("bob"),
                command,
            )];
        })
        .unwrap();
    refresh(&alice.node).await.unwrap();
    let (_, list) = read(&alice, "/api/conversations").await;
    assert!(
        list["agents"]
            .as_array()
            .unwrap()
            .iter()
            .all(|agent| agent["team"] != "web"),
        "{list}"
    );
    let (status, _) = read(&alice, "/api/orgs/acme/teams/web/conversations/lead").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn the_agent_with_the_newest_conversation_comes_first_and_those_with_none_after_in_the_views_order(
) {
    let (alice, memory, phone) = ready().await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("swe-1"), agent("designer")];
    let mut signed = written(&alice, &phone, "app", "Ship it?");
    signed.body.to = "swe-1".into();
    let signed = agency_proto::Signed::sign(
        agency_proto::Kind::Message,
        signed.body,
        phone.public().device_id(),
        &phone,
    )
    .unwrap();
    assert_eq!(
        send(&alice, MESSAGES, &signed).await.0,
        StatusCode::ACCEPTED
    );
    deliver_due(&alice.node).await.unwrap();
    let (_, list) = read(&alice, "/api/conversations").await;
    let order: Vec<&str> = list["agents"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|agent| agent["talkWith"].as_str())
        .collect();
    assert_eq!(order, ["swe-1", "lead", "designer"], "{list}");
}

#[tokio::test]
async fn a_team_here_that_another_member_owns_offers_its_owner_s_agents_to_nobody_else() {
    let (alice, _, _) = ready().await;
    let _bob = common::joined_bob(&alice).await;
    let ops = agency_proto::org::TeamPlace::new(id("ops"), "Ops", alice.url());
    agency_core::orgs::add_team(&alice.node, &id("acme"), ops).unwrap();
    alice
        .node
        .update_config(|config| {
            let command = agency_core::config::RuntimeCommand::of(vec!["/nonexistent".into()]);
            config.teams.push(agency_core::config::HostedTeam::new(
                id("acme"),
                id("ops"),
                id("bob"),
                command,
            ))
        })
        .unwrap();
    let (_, list) = read(&alice, "/api/conversations").await;
    assert!(
        list["agents"]
            .as_array()
            .unwrap()
            .iter()
            .all(|agent| agent["team"] != "ops"),
        "{list}"
    );
    assert!(list["agents"]
        .as_array()
        .unwrap()
        .iter()
        .any(|agent| agent["team"] == "app"));
    let (status, _) = read(&alice, "/api/orgs/acme/teams/ops/conversations/lead").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn each_state_of_a_message_is_read_as_it_is_kept_and_only_a_refused_one_has_a_reason() {
    use agency_core::conversations::MessageState;
    let (alice, _, _) = ready().await;
    let record = |n: u8, state: MessageState, reason: Option<&str>| ConversationRecord {
        member: id("alice"),
        participant: "lead".into(),
        at: alice.node.now_text(),
        taken_at: alice.node.now_text(),
        entry: RecordEntry::Message {
            id: agency_proto::EnvelopeId::from_bytes([n; 16]),
            text: format!("message {n}"),
            state,
            reason: reason.map(str::to_owned),
            is_unconfirmed: false,
        },
        seq: 0,
        handed: None,
    };
    let records = vec![
        record(1, MessageState::Queued, None),
        record(2, MessageState::Delivered, None),
        record(3, MessageState::Expired, None),
        record(
            4,
            MessageState::Refused,
            Some("only the owner of this team writes to its agents"),
        ),
    ];
    store(&alice.node, &id("acme"), &id("app"), records).unwrap();
    let (_, conversation) = read(&alice, "/api/orgs/acme/teams/app/conversations/lead").await;
    let read: Vec<(&str, Option<&str>)> = conversation["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| (entry["state"].as_str().unwrap(), entry["reason"].as_str()))
        .collect();
    assert_eq!(
        read,
        [
            ("queued", None),
            ("delivered", None),
            ("expired", None),
            (
                "refused",
                Some("only the owner of this team writes to its agents")
            ),
        ],
        "{conversation}"
    );
}

/// A held reply's words are never kept: a runtime that names a held reply and gives words with it has nothing of them
/// written, and no client reads them.
#[tokio::test]
async fn a_held_reply_that_comes_with_words_keeps_none_of_them() {
    let (alice, memory, phone) = ready().await;
    let signed = written(&alice, &phone, "app", "What is the key?");
    assert_eq!(
        send(&alice, MESSAGES, &signed).await.0,
        StatusCode::ACCEPTED
    );
    deliver_due(&alice.node).await.unwrap();
    let secret = "AKIAIOSFODNN7EXAMPLQ";
    let mut with_words = held(&alice, 1, &signed.body.id);
    with_words.text = Some(secret.into());
    memory.lock().unwrap().conversation = vec![delivered(&alice, &signed.body.id), with_words];
    read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();
    let kept = alice
        .node
        .store()
        .conversation(&id("acme"), &id("app"))
        .unwrap();
    assert!(!format!("{kept:?}").contains(secret), "{kept:?}");
    let (_, conversation) = read(&alice, "/api/orgs/acme/teams/app/conversations/lead").await;
    assert!(!conversation.to_string().contains(secret), "{conversation}");
}
