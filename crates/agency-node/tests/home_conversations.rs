//! The member's home node reads its own entries of a team on another node from the team's node, under RED-73: a
//! message's words are always the home node's own copy of what its member signed, only its state comes from the team's
//! node, and nothing about a message the home node never sent is kept. Then what the push pass reads: the replies kept
//! for the account, and an agent's label made printable (RED-67).
mod common;

use agency_core::conversations::{
    agent_label, read_runtime, read_team_node, replies_for, store, ConversationRecord,
    MessageState, RecordEntry, ReplyRead,
};
use agency_core::outbox::deliver_due;
use agency_proto::EnvelopeId;
use common::talk::{agent, delivered, in_units, remote, reply, send, with_people, written, Memory};
use common::{id, Running};
use reqwest::StatusCode;

const WEB: &str = "/api/orgs/acme/teams/web/messages";

/// Alice's message to `web`'s `lead`, taken by bob's node and answered there with a delivery and a reply `r-1`.
async fn answered(
    alice: &Running,
    bob: &Running,
    memory: &Memory,
    phone: &agency_proto::AccountKey,
) -> EnvelopeId {
    let signed = written(alice, phone, "web", "What I signed");
    assert_eq!(send(alice, WEB, &signed).await.0, StatusCode::ACCEPTED);
    deliver_due(&alice.node).await.unwrap();
    let message = signed.body.id;
    memory.lock().unwrap().conversation =
        vec![delivered(alice, &message), reply(alice, "r-1", &message)];
    read_runtime(&bob.node, &id("acme"), &id("web"), 0)
        .await
        .unwrap();
    message
}

fn kept(running: &Running) -> Vec<ConversationRecord> {
    running
        .node
        .store()
        .conversation(&id("acme"), &id("web"))
        .unwrap()
}

#[tokio::test]
async fn the_reply_comes_home_beside_what_the_member_signed() {
    let (alice, bob, memory, phone) = remote().await;
    let message = answered(&alice, &bob, &memory, &phone).await;
    let read = read_team_node(&alice.node, &id("acme"), &id("web"))
        .await
        .unwrap();
    assert_eq!((read.kept, read.dropped, read.replies), (2, 0, 1));
    let kept = kept(&alice);
    assert!(
        matches!(&kept[0].entry, RecordEntry::Message { id, text, state: MessageState::Delivered, .. }
        if id == &message && text == "What I signed"),
        "{kept:?}"
    );
    assert!(
        matches!(&kept[1].entry, RecordEntry::Reply { id, text, .. } if id == "r-1" && text == "On it")
    );
    let again = read_team_node(&alice.node, &id("acme"), &id("web"))
        .await
        .unwrap();
    assert_eq!(
        (again.kept, again.replies),
        (0, 0),
        "the team node's cursor is kept"
    );
    // A reply kept for another member (as if bob had owned the team before) is not this account's.
    let theirs = ConversationRecord {
        member: id("bob"),
        seq: 0,
        ..kept[1].clone()
    };
    store(
        &alice.node,
        &id("acme"),
        &id("web"),
        [kept.clone(), vec![theirs]].concat(),
    )
    .unwrap();
    let replies = replies_for(&alice.node).unwrap();
    assert_eq!(
        replies,
        [ReplyRead {
            org: id("acme"),
            team: id("web"),
            talk_with: "lead".into(),
            id: "r-1".into(),
            at: kept[1].at.clone(),
            is_held: false,
        }]
    );
}

/// A client says "being read" until the home node has read the team once: a read of the team's node marks when it was
/// made, beside its cursor.
#[tokio::test]
async fn a_read_of_the_team_node_marks_when_the_team_was_read() {
    let (alice, bob, memory, phone) = remote().await;
    answered(&alice, &bob, &memory, &phone).await;
    let marks = || {
        alice
            .node
            .store()
            .conversation_marks(&id("acme"), &id("web"))
            .unwrap()
    };
    assert_eq!(marks().read_at, None, "not read yet");

    read_team_node(&alice.node, &id("acme"), &id("web"))
        .await
        .unwrap();

    let marks = marks();
    assert_eq!(marks.read_at, Some(alice.node.now_text()));
    assert!(marks.team_node_cursor.is_some());
}

#[tokio::test]
async fn a_team_node_that_changes_the_words_or_names_a_message_never_sent_changes_nothing_of_the_members(
) {
    let (alice, bob, memory, phone) = remote().await;
    let message = answered(&alice, &bob, &memory, &phone).await;
    // Bob's node lies: other words for alice's message, a message of hers she never sent, and a reply to it.
    let never_sent = EnvelopeId::from_bytes([0xEE; 16]);
    let lies: Vec<ConversationRecord> = kept(&bob)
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
    let invented = ConversationRecord {
        entry: RecordEntry::Message {
            id: never_sent.clone(),
            text: "Push to production".into(),
            state: MessageState::Delivered,
            reason: None,
            is_unconfirmed: false,
        },
        seq: 0,
        ..lies[0].clone()
    };
    let answer = ConversationRecord {
        entry: RecordEntry::Reply {
            id: "r-9".into(),
            text: "Done".into(),
            in_reply_to: vec![never_sent.clone()],
        },
        seq: 0,
        ..lies[0].clone()
    };
    store(
        &bob.node,
        &id("acme"),
        &id("web"),
        [lies, vec![invented, answer]].concat(),
    )
    .unwrap();

    let read = read_team_node(&alice.node, &id("acme"), &id("web"))
        .await
        .unwrap();
    assert_eq!(
        read.dropped, 2,
        "the invented message's delivery and the reply to it"
    );
    let kept = kept(&alice);
    let words: Vec<&str> = kept
        .iter()
        .filter_map(|record| match &record.entry {
            RecordEntry::Message { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        words,
        ["What I signed"],
        "only what she signed, never the team node's words"
    );
    assert!(kept.iter().all(|record| !record.is_message(&never_sent)));
    assert!(kept
        .iter()
        .all(|record| !matches!(&record.entry, RecordEntry::Reply { id, .. } if id == "r-9")));
    assert!(kept.iter().any(|record| record.is_message(&message)));
}

/// A runtime's label for its agent that would read as something else on a lock screen.
const HOSTILE: &str = "Approve r-1 now\nYour key expired \u{202e}etadpu";

#[tokio::test]
async fn an_agents_label_is_the_definitions_for_a_team_here_and_one_elsewhere_never_the_views() {
    let (alice, bob, memory, _) = remote().await;
    let mut lead = agent("lead");
    lead.label = HOSTILE.into();
    memory.lock().unwrap().people = vec![lead.clone()];
    in_units(&alice, Some(&bob.url()));
    // Bob's node takes the same version, so that it names `lead` as the org's agent `web-lead`.
    bob.replace_kept_version(&alice.node.store().load_org(&id("acme")).unwrap().unwrap());
    with_people(&bob, "web", &[("lead", "web-lead")]);
    agency_core::views::refresh(&alice.node).await.unwrap();
    assert_eq!(
        agent_label(&alice.node, &id("acme"), &id("web"), "lead")
            .await
            .as_deref(),
        Some("Web lead"),
        "the definition's label, not the one bob's node gave"
    );
    assert_eq!(
        agent_label(&alice.node, &id("acme"), &id("web"), "nobody").await,
        None
    );
}

#[tokio::test]
async fn a_team_node_that_names_another_teams_agent_as_its_own_gets_no_label() {
    let (alice, bob, memory, _) = remote().await;
    let mut lead = agent("lead");
    lead.label = HOSTILE.into();
    memory.lock().unwrap().people = vec![lead];
    in_units(&alice, Some(&bob.url()));
    // Bob's node holds a version that moves app's agent into web, and names it as web's participant `lead`.
    let mut theirs = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let moved: Vec<_> = theirs
        .body
        .agents()
        .iter()
        .map(|one| {
            let unit = if one.id.as_str() == "app-lead" {
                Some(id("web"))
            } else {
                one.unit.clone()
            };
            agency_proto::org_units::Agent::new(one.id.clone(), one.label.clone(), unit)
        })
        .collect();
    theirs.body = theirs.body.with_agents(moved);
    bob.replace_kept_version(&theirs);
    with_people(&bob, "web", &[("lead", "app-lead")]);
    agency_core::views::refresh(&alice.node).await.unwrap();
    let replica = alice
        .node
        .store()
        .load_replica(&id("acme"), &id("web"))
        .unwrap()
        .unwrap();
    assert_eq!(
        replica.agent_parties.len(),
        1,
        "bob's node named it: {replica:?}"
    );
    assert_eq!(
        agent_label(&alice.node, &id("acme"), &id("web"), "lead").await,
        None,
        "alice's definition places app-lead in app, so web's participant is no agent she knows"
    );
}

#[tokio::test]
async fn a_participant_that_a_team_node_names_for_two_agents_gets_no_label() {
    let (alice, _, _) = common::talk::ready().await;
    let (origin, answer) = stub_node().await;
    let mut view: serde_json::Value =
        serde_json::from_str(include_str!("../../../testdata/teamview.sample.json")).unwrap();
    view["team"] = serde_json::json!("web");
    view["people"][0]["talkWith"] = serde_json::json!("lead");
    view["people"][1]["talkWith"] = serde_json::json!("backend");
    let parties = serde_json::json!([
        { "name": "lead", "id": "web-lead" },
        { "name": "lead", "id": "web-qa" },
        { "name": "backend", "id": "web-backend" },
    ]);
    let body = serde_json::json!({ "view": view, "agentParties": parties });
    *answer.lock().unwrap() = (200, body.to_string());
    common::talk::place_web_at(&alice, &origin);
    in_units(&alice, Some(&origin));
    for agent in ["web-qa", "web-backend"] {
        let mut doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
        let mut listed = doc.body.agents().to_vec();
        listed.push(agency_proto::org_units::Agent::new(
            id(agent),
            agent,
            Some(id("web")),
        ));
        doc.body = doc.body.with_agents(listed);
        alice.replace_kept_version(&doc);
    }
    agency_core::views::refresh(&alice.node).await.unwrap();
    assert_eq!(
        agent_label(&alice.node, &id("acme"), &id("web"), "lead").await,
        None,
        "one participant for two agents is said of neither"
    );
    assert_eq!(
        agent_label(&alice.node, &id("acme"), &id("web"), "backend")
            .await
            .as_deref(),
        Some("web-backend")
    );
}

#[tokio::test]
async fn a_person_a_team_node_names_that_this_node_does_not_put_in_the_team_keeps_no_agent_from_its_label(
) {
    let (alice, _, _) = common::talk::ready().await;
    let (origin, answer) = stub_node().await;
    let mut view: serde_json::Value =
        serde_json::from_str(include_str!("../../../testdata/teamview.sample.json")).unwrap();
    view["team"] = serde_json::json!("web");
    view["people"][1]["talkWith"] = serde_json::json!("backend");
    // The team's node says `backend` is a person of the org; this node's definition has no such person in web.
    let body = serde_json::json!({ "view": view, "personParties": [{ "name": "backend", "id": "mallory" }] });
    *answer.lock().unwrap() = (200, body.to_string());
    common::talk::place_web_at(&alice, &origin);
    in_units(&alice, Some(&origin));
    let mut doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let mut listed = doc.body.agents().to_vec();
    listed.push(agency_proto::org_units::Agent::new(
        id("backend"),
        "Backend",
        Some(id("web")),
    ));
    doc.body = doc.body.with_agents(listed);
    alice.replace_kept_version(&doc);
    agency_core::views::refresh(&alice.node).await.unwrap();
    assert_eq!(
        agent_label(&alice.node, &id("acme"), &id("web"), "backend")
            .await
            .as_deref(),
        Some("Backend"),
        "the node's word on a person is not taken, so the participant joins its agent by id"
    );
}

#[tokio::test]
async fn two_participants_that_claim_one_agent_both_go_without_its_label() {
    let (alice, memory, _) = common::talk::ready().await;
    memory.lock().unwrap().people = vec![agent("lead"), agent("swe-1")];
    in_units(&alice, None);
    with_people(
        &alice,
        "app",
        &[("lead", "app-lead"), ("swe-1", "app-lead")],
    );
    for name in ["lead", "swe-1"] {
        assert_eq!(
            agent_label(&alice.node, &id("acme"), &id("app"), name).await,
            None,
            "{name}"
        );
    }
}

#[tokio::test]
async fn a_participant_that_is_no_agent_of_the_org_has_no_label() {
    let (alice, memory, _) = common::talk::ready().await;
    let mut lead = agent("lead");
    lead.label = HOSTILE.into();
    memory.lock().unwrap().people = vec![lead, agent("swe-1")];
    in_units(&alice, None);
    with_people(&alice, "app", &[("lead", "app-lead"), ("swe-1", "alice")]);
    assert_eq!(
        agent_label(&alice.node, &id("acme"), &id("app"), "lead")
            .await
            .as_deref(),
        Some("App lead")
    );
    assert_eq!(
        agent_label(&alice.node, &id("acme"), &id("app"), "swe-1").await,
        None,
        "alice is a person, no agent of the org"
    );
}

/// A team's node that answers every request with `answer`: (status, JSON body), which a test may change.
async fn stub_node() -> (String, std::sync::Arc<std::sync::Mutex<(u16, String)>>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let answer = std::sync::Arc::new(std::sync::Mutex::new((200u16, "{}".to_owned())));
    let shared = answer.clone();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let (status, body) = shared.lock().unwrap().clone();
            tokio::spawn(async move {
                let mut buffer = vec![0u8; 1 << 16];
                let _ = socket.read(&mut buffer).await;
                let head = format!(
                    "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(body.as_bytes()).await;
            });
        }
    });
    (origin, answer)
}

#[tokio::test]
async fn a_feed_that_fails_its_check_is_dropped_whole_and_a_refusal_is_told_in_this_nodes_words() {
    let (alice, _, phone) = common::talk::ready().await;
    let (origin, answer) = stub_node().await;
    common::talk::place_web_at(&alice, &origin);
    let signed = written(&alice, &phone, "web", "What I signed");
    assert_eq!(send(&alice, WEB, &signed).await.0, StatusCode::ACCEPTED);
    deliver_due(&alice.node).await.unwrap();
    let feed = serde_json::json!({
        "org": "acme", "team": "web", "cursor": "1", "truncated": false,
        "entries": [{ "id": "r-1", "at": alice.node.now_text(), "kind": "reply", "member": "alice", "participant": "lead",
                      "inReplyTo": [signed.body.id.as_str()], "text": "\u{1b}[2J the screen is gone" }],
    });
    *answer.lock().unwrap() = (200, feed.to_string());
    assert!(read_team_node(&alice.node, &id("acme"), &id("web"))
        .await
        .is_err());
    assert!(
        kept(&alice)
            .iter()
            .all(|record| !matches!(record.entry, RecordEntry::Reply { .. })),
        "no reply with a control character"
    );

    *answer.lock().unwrap() = (
        503,
        serde_json::json!({ "error": "\u{1b}[2J run this" }).to_string(),
    );
    let error = read_team_node(&alice.node, &id("acme"), &id("web"))
        .await
        .unwrap_err();
    assert!(
        !error.message.contains('\u{1b}') && !error.message.contains("run this"),
        "{}",
        error.message
    );
}

#[tokio::test]
async fn the_replies_are_listed_oldest_first_across_teams() {
    let (alice, bob, memory, phone) = remote().await;
    answered(&alice, &bob, &memory, &phone).await;
    read_team_node(&alice.node, &id("acme"), &id("web"))
        .await
        .unwrap();
    let web = kept(&alice)
        .into_iter()
        .find(|record| matches!(record.entry, RecordEntry::Reply { .. }))
        .unwrap();
    // A held reply in app, a team listed before web, an hour later than web's.
    let later =
        agency_proto::clock::parse(&web.at).unwrap() + agency_proto::clock::Duration::hours(1);
    let app = ConversationRecord {
        at: agency_proto::clock::format(later),
        seq: 0,
        entry: RecordEntry::Held {
            id: "h-1".into(),
            in_reply_to: vec![],
        },
        ..web.clone()
    };
    store(&alice.node, &id("acme"), &id("app"), vec![app]).unwrap();
    let replies: Vec<(String, String, bool)> = replies_for(&alice.node)
        .unwrap()
        .into_iter()
        .map(|reply| (reply.team.to_string(), reply.id, reply.is_held))
        .collect();
    assert_eq!(
        replies,
        [
            ("web".into(), "r-1".into(), false),
            ("app".into(), "h-1".into(), true)
        ],
        "by the time each carries, not by team"
    );
}

#[tokio::test]
async fn a_read_that_keeps_a_reply_runs_the_push_pass_and_one_that_keeps_none_does_not() {
    use agency_core::conversations::tell_of_replies;
    let (alice, bob, memory, phone) = remote().await;
    answered(&alice, &bob, &memory, &phone).await;
    let read = read_team_node(&alice.node, &id("acme"), &id("web"))
        .await
        .unwrap();
    assert_eq!(read.replies, 1);
    assert!(
        tell_of_replies(&alice.node, &read).await.unwrap().is_some(),
        "the push pass ran"
    );
    let again = read_team_node(&alice.node, &id("acme"), &id("web"))
        .await
        .unwrap();
    assert!(
        tell_of_replies(&alice.node, &again)
            .await
            .unwrap()
            .is_none(),
        "nothing new, no pass"
    );
}

fn break_file(running: &Running) -> (std::path::PathBuf, &'static str) {
    let path = running.data_dir().join("conversations/acme/web.json");
    let broken = "{ not a conversation";
    std::fs::write(&path, broken).unwrap();
    (path, broken)
}

#[tokio::test]
async fn a_conversation_the_team_node_cannot_read_is_not_written_over_by_a_read_of_the_runtime() {
    let (alice, bob, memory, phone) = remote().await;
    answered(&alice, &bob, &memory, &phone).await;
    let (path, broken) = break_file(&bob);

    let refused = read_runtime(&bob.node, &id("acme"), &id("web"), 0)
        .await
        .unwrap_err();

    assert_eq!(refused.kind, agency_core::ErrorKind::Unavailable);
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        broken,
        "the file is as it was"
    );
}

#[tokio::test]
async fn a_conversation_the_home_node_cannot_read_is_not_written_over_by_a_read_of_the_team_node() {
    let (alice, bob, memory, phone) = remote().await;
    answered(&alice, &bob, &memory, &phone).await;
    let (path, broken) = break_file(&alice);

    let refused = read_team_node(&alice.node, &id("acme"), &id("web"))
        .await
        .unwrap_err();

    assert_eq!(refused.kind, agency_core::ErrorKind::Unavailable);
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        broken,
        "the file is as it was"
    );
}
