//! The team's node reads its runtime's conversation and keeps only what is about messages it handed over (RED-70), and
//! answers a member's home node with that member's own entries, from what it keeps, after the cursor it gave.
mod common;

use agency_adapters::peers::read_headers;
use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::conversations::{read_runtime, MessageState, RecordEntry};
use agency_core::outbox::deliver_due;
use agency_core::read_auth::{sign_for_peer, sign_read};
use agency_proto::conversation::{ConversationEntry, ConversationEntryKind, ConversationFeed};
use agency_proto::{AccountKey, EnvelopeId, Id, Timestamp};
use common::talk::{agent, place_web_at, ready, send, written, Memory, MESSAGES};
use common::{id, joined, joined_bob, memory_runtime, node, Running};
use reqwest::{Client, StatusCode};

fn entry(alice: &Running, kind: ConversationEntryKind, name: &str) -> ConversationEntry {
    ConversationEntry {
        id: name.into(),
        at: Timestamp::parse(&alice.node.now_text()).unwrap(),
        kind,
        member: id("alice"),
        participant: "lead".into(),
        message: None,
        in_reply_to: vec![],
        text: None,
    }
}

fn delivered(alice: &Running, message: &EnvelopeId) -> ConversationEntry {
    ConversationEntry {
        message: Some(message.clone()),
        ..entry(alice, ConversationEntryKind::Delivered, "e-1")
    }
}

fn reply(alice: &Running, name: &str, answers: &EnvelopeId) -> ConversationEntry {
    ConversationEntry {
        in_reply_to: vec![answers.clone()],
        text: Some("On it".into()),
        ..entry(alice, ConversationEntryKind::Reply, name)
    }
}

/// A message from alice's phone, taken by her node and handed to the team's runtime.
async fn handed(alice: &Running, phone: &AccountKey) -> EnvelopeId {
    let signed = written(alice, phone, "app", "Where are we?");
    assert_eq!(send(alice, MESSAGES, &signed).await.0, StatusCode::ACCEPTED);
    deliver_due(&alice.node).await.unwrap();
    signed.body.id
}

/// The runtime answers a delivery and a reply to alice's message, and a reply to a message nobody sent.
async fn answered(alice: &Running, memory: &Memory, phone: &AccountKey) -> EnvelopeId {
    let message = handed(alice, phone).await;
    memory.lock().unwrap().conversation = vec![
        delivered(alice, &message),
        reply(alice, "r-1", &message),
        reply(alice, "r-2", &EnvelopeId::from_bytes([0xEE; 16])),
    ];
    message
}

/// A federation read of alice's team's conversations by `reader` as `account`, signed for `signed`, sent to `sent`.
async fn read(
    alice: &Running,
    reader: &Running,
    account: &Id,
    signed: &str,
    sent: &str,
) -> (StatusCode, String) {
    let auth = sign_read(reader.node.key(), account, "GET", signed, reader.node.now());
    let mut request = Client::new().get(format!("{}{sent}", alice.url()));
    for (name, value) in read_headers(&auth) {
        request = request.header(name, value);
    }
    let response = request.send().await.unwrap();
    (response.status(), response.text().await.unwrap())
}

/// Alice's node, and bob's, which runs `web` for her (she owns it), with the agent `lead`; the org's latest version is
/// on bob's node.
async fn remote() -> (Running, Running, Memory, AccountKey) {
    let (alice, _, phone) = ready().await;
    let (runtime, memory) = memory_runtime();
    let bob = joined(&alice, node("bob", runtime).await).await;
    bob.node
        .update_config(|config| {
            let command = RuntimeCommand::of(vec!["/nonexistent".into()]);
            config
                .teams
                .push(HostedTeam::new(id("acme"), id("web"), id("alice"), command))
        })
        .unwrap();
    place_web_at(&alice, &bob.url());
    deliver_due(&alice.node).await.unwrap();
    memory.lock().unwrap().people = vec![agent("lead")];
    (alice, bob, memory, phone)
}

/// Alice's home node's read of her own entries of `web` on bob's node, a second after the last.
async fn own_feed(alice: &Running, bob: &Running, query: &str) -> ConversationFeed {
    let path = format!("/fed/v1/teams/acme/web/conversations?{query}");
    // A second apart, so that no read is a copy of another (a copy is refused).
    alice
        .clock
        .advance(agency_proto::clock::Duration::seconds(1));
    let auth = sign_for_peer(&alice.node, &id("acme"), &bob.url(), &path);
    let mut request = Client::new().get(format!("{}{path}", bob.url()));
    for (name, value) in read_headers(&auth) {
        request = request.header(name, value);
    }
    let response = request.send().await.unwrap();
    let (status, text) = (response.status(), response.text().await.unwrap());
    assert_eq!(status, StatusCode::OK, "{text}");
    serde_json::from_str(&text).unwrap()
}

#[tokio::test]
async fn the_team_node_keeps_a_reply_to_its_owners_message_and_drops_one_to_no_message_of_theirs() {
    let (alice, memory, phone) = ready().await;
    let message = answered(&alice, &memory, &phone).await;
    let read = read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();
    assert_eq!((read.kept, read.dropped), (2, 1));
    let kept = alice.node.store().conversation(&id("acme"), &id("app"));
    assert!(
        matches!(&kept[0].entry, RecordEntry::Message { id, state: MessageState::Delivered, .. } if id == &message)
    );
    assert!(
        matches!(&kept[1..], [one] if matches!(&one.entry, RecordEntry::Reply { id, .. } if id == "r-1")),
        "{kept:?}"
    );
    let again = read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();
    assert_eq!(
        (again.kept, again.dropped),
        (0, 0),
        "the runtime's cursor is kept"
    );
}

#[tokio::test]
async fn the_feed_answers_the_owner_their_entries_after_its_cursor_from_what_the_node_kept() {
    let (alice, bob, memory, phone) = remote().await;
    let signed = written(&alice, &phone, "web", "Where are we?");
    assert_eq!(
        send(&alice, "/api/orgs/acme/teams/web/messages", &signed)
            .await
            .0,
        StatusCode::ACCEPTED
    );
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(
        memory.lock().unwrap().messages.len(),
        1,
        "bob's node handed it to the runtime"
    );
    let message = signed.body.id;
    let before = own_feed(&alice, &bob, "limit=500").await;
    assert!(
        before.entries.is_empty(),
        "a message that waits is no entry"
    );
    memory.lock().unwrap().conversation =
        vec![delivered(&alice, &message), reply(&alice, "r-1", &message)];
    read_runtime(&bob.node, &id("acme"), &id("web"), 0)
        .await
        .unwrap();
    let since = own_feed(&alice, &bob, &format!("after={}&limit=500", before.cursor)).await;
    assert_eq!(
        since.entries.len(),
        2,
        "a message that changed is read again after the cursor"
    );

    let feed = own_feed(&alice, &bob, "limit=500").await;
    feed.check(&id("acme"), &id("web"), 500).unwrap();
    let ids: Vec<&str> = feed.entries.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(
        ids,
        [format!("delivered-{}", message.as_str()).as_str(), "r-1"]
    );
    assert_eq!(feed.entries[1].text.as_deref(), Some("On it"));
    assert!(
        feed.entries
            .iter()
            .all(|one| one.kind == ConversationEntryKind::Reply || one.text.is_none()),
        "never a message's text"
    );

    let first = own_feed(&alice, &bob, "limit=1").await;
    assert_eq!((first.entries.len(), first.truncated), (1, true));
    let rest = own_feed(&alice, &bob, &format!("after={}&limit=500", first.cursor)).await;
    assert_eq!(
        rest.entries
            .iter()
            .map(|one| one.id.as_str())
            .collect::<Vec<_>>(),
        ["r-1"]
    );
    let none = own_feed(&alice, &bob, &format!("after={}&limit=500", feed.cursor)).await;
    assert!(none.entries.is_empty());
    assert_eq!(none.cursor, feed.cursor);

    memory
        .lock()
        .unwrap()
        .conversation
        .push(reply(&alice, "r-3", &message));
    // The same read again a second later: a copy of a read is refused.
    alice
        .clock
        .advance(agency_proto::clock::Duration::seconds(1));
    let unread = own_feed(&alice, &bob, &format!("after={}&limit=500", feed.cursor)).await;
    assert!(
        unread.entries.is_empty(),
        "the feed is what the node kept, never the runtime's word"
    );
}

#[tokio::test]
async fn a_member_who_owns_no_team_here_reads_an_empty_feed_and_a_read_for_another_query_is_not_found(
) {
    let (alice, memory, phone) = ready().await;
    answered(&alice, &memory, &phone).await;
    read_runtime(&alice.node, &id("acme"), &id("app"), 0)
        .await
        .unwrap();
    let bob = joined_bob(&alice).await;
    let path = "/fed/v1/teams/acme/app/conversations?limit=500";
    let (status, text) = read(&alice, &bob, &id("bob"), path, path).await;
    assert_eq!(status, StatusCode::OK, "{text}");
    let feed: ConversationFeed = serde_json::from_str(&text).unwrap();
    assert!(
        feed.entries.is_empty(),
        "nothing of bob's, and no word of alice's"
    );

    // Entries of bob's kept here (he owned the team before): still none, since he owns no team here now.
    let kept = alice.node.store().conversation(&id("acme"), &id("app"));
    let his: Vec<_> = kept
        .iter()
        .map(|one| agency_core::conversations::ConversationRecord {
            member: id("bob"),
            seq: 0,
            ..one.clone()
        })
        .collect();
    agency_core::conversations::store(&alice.node, &id("acme"), &id("app"), [kept, his].concat())
        .unwrap();
    bob.clock.advance(agency_proto::clock::Duration::seconds(1));
    let (_, text) = read(&alice, &bob, &id("bob"), path, path).await;
    let feed: ConversationFeed = serde_json::from_str(&text).unwrap();
    assert!(feed.entries.is_empty(), "{feed:?}");

    let other = "/fed/v1/teams/acme/app/conversations?after=0&limit=500";
    assert_eq!(
        read(&alice, &alice, &id("alice"), path, other).await.0,
        StatusCode::NOT_FOUND
    );
    let stranger = AccountKey::generate();
    let auth = sign_read(&stranger, &id("mallory"), "GET", path, alice.node.now());
    let mut request = Client::new().get(format!("{}{path}", alice.url()));
    for (name, value) in read_headers(&auth) {
        request = request.header(name, value);
    }
    assert_eq!(
        request.send().await.unwrap().status(),
        StatusCode::NOT_FOUND
    );
}
