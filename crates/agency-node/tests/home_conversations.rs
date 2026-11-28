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
use common::talk::{agent, delivered, remote, reply, send, written, Memory};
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
    running.node.store().conversation(&id("acme"), &id("web"))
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
    let replies = replies_for(&alice.node);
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

#[tokio::test]
async fn an_agents_label_is_read_printable_for_a_team_here_and_one_elsewhere() {
    let (alice, _bob, memory, _) = remote().await;
    let mut lead = agent("lead");
    lead.label = "Lead\u{202e}dael".into();
    memory.lock().unwrap().people = vec![lead.clone()];
    agency_core::views::refresh(&alice.node).await.unwrap();
    let elsewhere = agent_label(&alice.node, &id("acme"), &id("web"), "lead")
        .await
        .unwrap();
    assert!(!elsewhere.contains('\u{202e}'), "{elsewhere:?}");
    assert!(elsewhere.starts_with("Lead"));
    assert_eq!(
        agent_label(&alice.node, &id("acme"), &id("web"), "nobody").await,
        None
    );
    assert!(agent_label(&alice.node, &id("acme"), &id("app"), "lead")
        .await
        .is_some_and(|label| label == "lead"));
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
