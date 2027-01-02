//! A member's message to an agent, from a client to the home node and on to the team: the Client API takes it at once
//! (202) after the checks that need no runtime and no peer, the outbox hands it to the team's runtime or the team's
//! node, a resend is answered as where it is, and for a team on another node the home node keeps its own copy of what
//! its member signed (RED-73), with what the outbox learns of it.
mod common;

use agency_core::conversations::{MessageState, RecordEntry};
use agency_core::outbox::deliver_due;
use agency_proto::{AccountKey, Kind, Signed};
use common::talk::{place_web_at, ready, ready_with, send, written, MESSAGES};
use common::{body, id, post, Running, TOKEN};
use reqwest::StatusCode;
use serde_json::json;

#[tokio::test]
async fn a_message_is_taken_at_once_then_handed_to_the_teams_runtime() {
    let (alice, memory, phone) = ready().await;
    let signed = written(&alice, &phone, "app", "Where are we?");
    let (status, answer) = send(&alice, MESSAGES, &signed).await;
    assert_eq!(
        (status, answer["outcome"].as_str()),
        (StatusCode::ACCEPTED, Some("queued")),
        "{answer}"
    );
    assert!(
        memory.lock().unwrap().messages.is_empty(),
        "the answer waits for no runtime"
    );
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(memory.lock().unwrap().messages.len(), 1);
    let (status, answer) = send(&alice, MESSAGES, &signed).await;
    assert_eq!(
        (status, answer["outcome"].as_str()),
        (StatusCode::OK, Some("delivered")),
        "a resend is told where it is"
    );
    assert_eq!(
        memory.lock().unwrap().messages.len(),
        1,
        "and is never handed over twice"
    );
}

#[tokio::test]
async fn another_message_under_the_same_id_is_a_conflict() {
    let (alice, _, phone) = ready().await;
    let signed = written(&alice, &phone, "app", "Where are we?");
    assert_eq!(
        send(&alice, MESSAGES, &signed).await.0,
        StatusCode::ACCEPTED
    );
    let mut other = signed.body.clone();
    other.text = "Stop everything".into();
    let other = Signed::sign(Kind::Message, other, signed.signer.clone(), &phone).unwrap();
    assert_eq!(send(&alice, MESSAGES, &other).await.0, StatusCode::CONFLICT);
}

#[tokio::test]
async fn the_home_node_checks_the_account_the_signature_and_the_time_before_it_keeps_anything() {
    let (alice, _, phone) = ready().await;
    let mut someone_else = written(&alice, &phone, "app", "hi").body;
    someone_else.account = id("bob");
    let signed = Signed::sign(
        Kind::Message,
        someone_else,
        phone.public().device_id(),
        &phone,
    )
    .unwrap();
    assert_eq!(
        send(&alice, MESSAGES, &signed).await.0,
        StatusCode::FORBIDDEN,
        "only its own account's"
    );

    let stranger = AccountKey::generate();
    let forged = Signed::sign(
        Kind::Message,
        written(&alice, &phone, "app", "hi").body,
        phone.public().device_id(),
        &stranger,
    )
    .unwrap();
    let (status, refused) = send(&alice, MESSAGES, &forged).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        refused["code"], "signatureDoesNotMatch",
        "the phone is listed and its key did not sign it: {refused}"
    );
    let unlisted = Signed::sign(
        Kind::Message,
        written(&alice, &phone, "app", "hi").body,
        stranger.public().device_id(),
        &stranger,
    )
    .unwrap();
    let (status, refused) = send(&alice, MESSAGES, &unlisted).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        refused["code"], "deviceNotListed",
        "no device of the account: {refused}"
    );

    let mut stale = written(&alice, &phone, "app", "hi").body;
    let earlier = agency_proto::clock::parse(&alice.node.now_text()).unwrap()
        - agency_proto::clock::Duration::minutes(61);
    stale.at = agency_proto::clock::format(earlier);
    let stale = Signed::sign(Kind::Message, stale, phone.public().device_id(), &phone).unwrap();
    assert_eq!(
        send(&alice, MESSAGES, &stale).await.0,
        StatusCode::BAD_REQUEST
    );

    let misplaced = written(&alice, &phone, "web", "hi");
    assert_eq!(
        send(&alice, MESSAGES, &misplaced).await.0,
        StatusCode::BAD_REQUEST,
        "sent to app, written for web"
    );
    assert!(
        alice.node.store().pending_parcels().unwrap().is_empty(),
        "nothing was kept"
    );
}

#[tokio::test]
async fn the_team_nodes_route_takes_a_checked_message_and_refuses_a_stranger_like_an_unknown_team()
{
    let (alice, memory, phone) = ready().await;
    let signed = written(&alice, &phone, "app", "hi");
    let (status, answer) = body(
        post(&alice, "/fed/v1/teams/acme/app/messages", &json!(signed))
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(
        (status, answer["taken"].as_bool()),
        (StatusCode::OK, Some(true)),
        "{answer}"
    );
    assert_eq!(memory.lock().unwrap().messages.len(), 1);
    let stranger = AccountKey::generate();
    let forged = Signed::sign(
        Kind::Message,
        written(&alice, &phone, "app", "x").body,
        phone.public().device_id(),
        &stranger,
    )
    .unwrap();
    let (status, _) = body(
        post(&alice, "/fed/v1/teams/acme/app/messages", &json!(forged))
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// A team the org places on another node: here, this node's own origin, which does not run it, so the team's node
/// refuses (404) what the home node sends.
fn place_web_elsewhere(alice: &Running) {
    place_web_at(alice, &alice.url());
}

fn own_copy(alice: &Running) -> Vec<agency_core::conversations::ConversationRecord> {
    alice
        .node
        .store()
        .conversation(&id("acme"), &id("web"))
        .unwrap()
}

#[tokio::test]
async fn for_a_team_on_another_node_the_home_node_keeps_its_own_copy_and_what_became_of_it() {
    let (alice, _, phone) = ready().await;
    place_web_elsewhere(&alice);
    let signed = written(&alice, &phone, "web", "What I signed");
    assert_eq!(
        send(&alice, "/api/orgs/acme/teams/web/messages", &signed)
            .await
            .0,
        StatusCode::ACCEPTED
    );
    let kept = own_copy(&alice);
    assert!(
        matches!(&kept[..], [record] if matches!(&record.entry,
        RecordEntry::Message { text, state: MessageState::Queued, .. } if text == "What I signed")),
        "{kept:?}"
    );
    deliver_due(&alice.node).await.unwrap();
    let kept = own_copy(&alice);
    assert!(
        matches!(&kept[..], [record] if matches!(&record.entry,
        RecordEntry::Message { state: MessageState::Refused, reason: Some(_), .. })),
        "the team's node refused: {kept:?}"
    );
}

#[tokio::test]
async fn a_message_still_in_the_outbox_after_its_hour_expires_and_is_not_sent() {
    let (alice, _, phone) = ready().await;
    place_web_elsewhere(&alice);
    let signed = written(&alice, &phone, "web", "Stop the release");
    assert_eq!(
        send(&alice, "/api/orgs/acme/teams/web/messages", &signed)
            .await
            .0,
        StatusCode::ACCEPTED
    );
    let later = agency_proto::clock::parse(&alice.node.now_text()).unwrap()
        + agency_proto::clock::Duration::minutes(61);
    alice.clock.set(&agency_proto::clock::format(later));
    deliver_due(&alice.node).await.unwrap();
    let kept = own_copy(&alice);
    assert!(
        matches!(&kept[..], [record] if matches!(&record.entry,
        RecordEntry::Message { state: MessageState::Expired, reason: None, .. })),
        "{kept:?}"
    );
    let refused = alice.node.store().refused_parcels().unwrap();
    assert_eq!(
        refused[0].last_error.as_deref(),
        Some(agency_core::outbox::EXPIRED_REASON)
    );
}

#[tokio::test]
async fn a_message_for_a_team_the_org_does_not_have_is_not_found_and_nothing_is_kept() {
    let (alice, _, phone) = ready().await;
    let signed = written(&alice, &phone, "nope", "hi");
    let (status, answer) = send(&alice, "/api/orgs/acme/teams/nope/messages", &signed).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{answer}");
    assert!(alice.node.store().pending_parcels().unwrap().is_empty());
}

#[tokio::test]
async fn another_text_under_an_id_the_team_already_took_is_a_conflict() {
    let (alice, memory, phone) = ready().await;
    let signed = written(&alice, &phone, "app", "Where are we?");
    assert_eq!(
        send(&alice, MESSAGES, &signed).await.0,
        StatusCode::ACCEPTED
    );
    deliver_due(&alice.node).await.unwrap();
    let mut other = signed.body.clone();
    other.text = "Stop everything".into();
    let other = Signed::sign(Kind::Message, other, signed.signer.clone(), &phone).unwrap();
    assert_eq!(send(&alice, MESSAGES, &other).await.0, StatusCode::CONFLICT);
    assert_eq!(memory.lock().unwrap().messages.len(), 1);
}

#[tokio::test]
async fn a_guest_never_sends_a_message() {
    use common::guests::{call, with_guest, CAROL};
    let (alice, laptop) = with_guest().await;
    let mut body = written(&alice, &laptop, "app", "hi").body;
    body.account = id("carol");
    let signed = Signed::sign(Kind::Message, body, laptop.public().device_id(), &laptop).unwrap();
    let (status, answer) = call(
        &alice,
        reqwest::Method::POST,
        MESSAGES,
        CAROL,
        Some(json!({ "message": signed })),
    )
    .await;
    assert_eq!(status, 403, "{answer}");
    assert!(alice.node.store().pending_parcels().unwrap().is_empty());
}

/// A team's node that refuses every message with `said`.
async fn refusing_node(said: String) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let body = serde_json::to_string(&json!({ "error": said })).unwrap();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let body = body.clone();
            tokio::spawn(async move {
                let mut buffer = vec![0u8; 1 << 16];
                let _ = socket.read(&mut buffer).await;
                let head = format!(
                    "HTTP/1.1 400 Bad Request\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(body.as_bytes()).await;
            });
        }
    });
    origin
}

#[tokio::test]
async fn a_team_nodes_refusal_is_kept_and_answered_in_this_nodes_own_words() {
    use agency_core::conversations::refusal::{OWNER_ONLY, REFUSED_BY_TEAM_NODE};
    for (said, kept) in [
        (
            "\u{1b}[2J\u{202e} your node was taken over".to_owned(),
            REFUSED_BY_TEAM_NODE,
        ),
        ("x".repeat(60_000), REFUSED_BY_TEAM_NODE),
        (OWNER_ONLY.to_owned(), OWNER_ONLY),
    ] {
        let (alice, _, phone) = ready().await;
        place_web_at(&alice, &refusing_node(said).await);
        let signed = written(&alice, &phone, "web", "hi");
        assert_eq!(
            send(&alice, "/api/orgs/acme/teams/web/messages", &signed)
                .await
                .0,
            StatusCode::ACCEPTED
        );
        deliver_due(&alice.node).await.unwrap();
        let copy = own_copy(&alice);
        assert!(
            matches!(&copy[..], [record] if matches!(&record.entry,
            RecordEntry::Message { state: MessageState::Refused, reason: Some(reason), .. } if reason == kept)),
            "{copy:?}"
        );
        let (status, answer) = send(&alice, "/api/orgs/acme/teams/web/messages", &signed).await;
        assert_eq!(
            (status, answer["error"].as_str()),
            (StatusCode::CONFLICT, Some(kept))
        );
    }
}

#[tokio::test]
async fn a_member_copy_without_its_parcel_goes_out_again_once_and_is_kept_once() {
    let (alice, _, phone) = ready().await;
    place_web_at(&alice, "http://127.0.0.1:9");
    let signed = written(&alice, &phone, "web", "hi");
    assert_eq!(
        send(&alice, "/api/orgs/acme/teams/web/messages", &signed)
            .await
            .0,
        StatusCode::ACCEPTED
    );
    alice
        .node
        .store()
        .remove_parcel(signed.body.id.as_str())
        .unwrap();
    assert_eq!(
        send(&alice, "/api/orgs/acme/teams/web/messages", &signed)
            .await
            .0,
        StatusCode::ACCEPTED
    );
    let waiting = alice.node.store().pending_parcels().unwrap();
    assert_eq!(
        waiting
            .iter()
            .filter(|parcel| parcel.id == signed.body.id.as_str())
            .count(),
        1
    );
    assert_eq!(own_copy(&alice).len(), 1);
}

/// A copy is never left without its parcel: when the parcel cannot be written, the copy just written is taken back, and
/// only that one; the member's other messages stay as they were.
#[tokio::test]
async fn a_copy_whose_parcel_cannot_be_written_is_taken_back_and_the_others_stay() {
    let (alice, _, phone) = ready().await;
    place_web_elsewhere(&alice);
    let (acme, web) = (id("acme"), id("web"));
    let first = written(&alice, &phone, "web", "First");
    agency_core::conversations::keep_message(&alice.node, &acme, &web, first.clone()).unwrap();
    let next = written(&alice, &phone, "web", "Next");
    // `keep_message` runs on this thread, so the outbox writes the parcel through this temporary path.
    let parcel = alice
        .data_dir()
        .join(format!("outbox/{}.json", next.body.id.as_str()));
    std::fs::create_dir(agency_adapters::files::temp_path(&parcel)).unwrap();

    let refused = agency_core::conversations::keep_message(&alice.node, &acme, &web, next.clone())
        .unwrap_err();

    assert_eq!(refused.kind, agency_core::error::ErrorKind::Unavailable);
    let kept = own_copy(&alice);
    assert!(
        matches!(&kept[..], [record] if record.is_message(&first.body.id)),
        "{kept:?}"
    );
    assert!(!parcel.exists());
}

#[tokio::test]
async fn at_most_thirty_messages_wait_for_one_team() {
    use agency_core::conversations::MOST_WAITING_PER_TEAM;
    let (alice, _, phone) = ready().await;
    place_web_at(&alice, "http://127.0.0.1:9");
    for _ in 0..MOST_WAITING_PER_TEAM {
        let signed = written(&alice, &phone, "web", "hi");
        assert_eq!(
            send(&alice, "/api/orgs/acme/teams/web/messages", &signed)
                .await
                .0,
            StatusCode::ACCEPTED
        );
    }
    let one_more = written(&alice, &phone, "web", "hi");
    let response = post(
        &alice,
        "/api/orgs/acme/teams/web/messages",
        &json!({ "message": one_more }),
    )
    .header("x-agency-token", TOKEN)
    .send()
    .await
    .unwrap();
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert!(response.headers().contains_key("retry-after"));
    assert_eq!(
        own_copy(&alice).len(),
        MOST_WAITING_PER_TEAM,
        "no copy without a parcel"
    );
    assert_eq!(
        send(&alice, MESSAGES, &written(&alice, &phone, "app", "hi"))
            .await
            .0,
        StatusCode::ACCEPTED,
        "another team's are not held"
    );
}

/// The conversation of acme/app as this node keeps it: for a team that runs here, the team's own record.
fn here(alice: &Running) -> Vec<agency_core::conversations::ConversationRecord> {
    alice
        .node
        .store()
        .conversation(&id("acme"), &id("app"))
        .unwrap()
}

#[tokio::test]
async fn a_message_a_team_on_this_node_refuses_is_kept_as_refused_with_why() {
    // A browser's key, which acme/app does not take (the hardware only, by default).
    let (alice, memory, browser) = ready_with(agency_proto::Custody::Browser).await;
    let signed = written(&alice, &browser, "app", "Where are we?");
    assert_eq!(
        send(&alice, MESSAGES, &signed).await.0,
        StatusCode::ACCEPTED
    );
    deliver_due(&alice.node).await.unwrap();
    assert!(
        memory.lock().unwrap().messages.is_empty(),
        "the runtime is never handed it"
    );
    let kept = here(&alice);
    assert!(
        matches!(&kept[..], [record] if record.member == id("alice") && record.participant == "lead"
            && matches!(&record.entry, RecordEntry::Message { id, text, state: MessageState::Refused, reason: Some(reason), .. }
                if id == &signed.body.id && text == "Where are we?" && reason == agency_core::conversations::refusal::CUSTODY)),
        "{kept:?}"
    );
    let (status, answer) = send(&alice, MESSAGES, &signed).await;
    assert_eq!(status, StatusCode::CONFLICT, "{answer}");
    assert!(
        answer
            .to_string()
            .contains(agency_core::conversations::refusal::CUSTODY),
        "{answer}"
    );
}

#[tokio::test]
async fn a_message_for_a_team_on_this_node_that_waited_past_its_hour_is_kept_as_expired() {
    let (alice, memory, phone) = ready().await;
    let signed = written(&alice, &phone, "app", "Stop the release");
    assert_eq!(
        send(&alice, MESSAGES, &signed).await.0,
        StatusCode::ACCEPTED
    );
    let later = agency_proto::clock::parse(&alice.node.now_text()).unwrap()
        + agency_proto::clock::Duration::minutes(61);
    alice.clock.set(&agency_proto::clock::format(later));
    deliver_due(&alice.node).await.unwrap();
    assert!(memory.lock().unwrap().messages.is_empty());
    let kept = here(&alice);
    assert!(
        matches!(&kept[..], [record] if matches!(&record.entry,
            RecordEntry::Message { state: MessageState::Expired, reason: None, .. })),
        "{kept:?}"
    );
}

#[tokio::test]
async fn a_runtimes_refusal_on_this_node_is_kept_once_in_the_runtimes_place() {
    let (alice, memory, phone) = ready().await;
    memory.lock().unwrap().refuses_message = Some(agency_proto::runtime::RuntimeError {
        status: 404,
        message: "gone".into(),
    });
    let signed = written(&alice, &phone, "app", "Where are we?");
    assert_eq!(
        send(&alice, MESSAGES, &signed).await.0,
        StatusCode::ACCEPTED
    );
    deliver_due(&alice.node).await.unwrap();
    let kept = here(&alice);
    assert!(
        matches!(&kept[..], [record] if matches!(&record.entry,
            RecordEntry::Message { state: MessageState::Refused, reason: Some(reason), .. }
                if reason == "no agent of this team takes messages at that target")),
        "one record, the team's own: {kept:?}"
    );
}

const BROKEN_CONVERSATION: &str = "{ not a conversation";

fn break_conversation(alice: &Running, team: &str) -> (std::path::PathBuf, String) {
    let path = alice
        .data_dir()
        .join(format!("conversations/acme/{team}.json"));
    let good = std::fs::read_to_string(&path).unwrap_or_default();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, BROKEN_CONVERSATION).unwrap();
    (path, good)
}

#[tokio::test]
async fn a_message_is_not_kept_while_the_conversation_cannot_be_read_and_it_is_not_written_over() {
    let (alice, _, phone) = ready().await;
    place_web_elsewhere(&alice);
    let url = "/api/orgs/acme/teams/web/messages";
    let first = written(&alice, &phone, "web", "What I signed");
    assert_eq!(send(&alice, url, &first).await.0, StatusCode::ACCEPTED);
    let (path, good) = break_conversation(&alice, "web");
    let waiting = agency_core::outbox::pending(&alice.node).unwrap().len();

    let next = written(&alice, &phone, "web", "And this");
    let (status, answer) = send(&alice, url, &next).await;

    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{answer}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), BROKEN_CONVERSATION);
    assert_eq!(
        agency_core::outbox::pending(&alice.node).unwrap().len(),
        waiting,
        "no parcel goes out for a message that was not kept"
    );
    std::fs::write(&path, good).unwrap();
    assert_eq!(send(&alice, url, &next).await.0, StatusCode::ACCEPTED);
}

#[tokio::test]
async fn a_refusal_of_a_team_on_this_node_is_not_written_into_a_conversation_it_cannot_read() {
    let (alice, memory, browser) = ready_with(agency_proto::Custody::Browser).await;
    let signed = written(&alice, &browser, "app", "Where are we?");
    assert_eq!(
        send(&alice, MESSAGES, &signed).await.0,
        StatusCode::ACCEPTED
    );
    let (path, _) = break_conversation(&alice, "app");

    deliver_due(&alice.node).await.unwrap();

    assert_eq!(std::fs::read_to_string(&path).unwrap(), BROKEN_CONVERSATION);
    assert!(memory.lock().unwrap().messages.is_empty());
}

#[tokio::test]
async fn what_a_team_node_answers_is_not_written_into_a_conversation_this_node_cannot_read() {
    let (alice, _, phone) = ready().await;
    place_web_at(&alice, &refusing_node("no".to_owned()).await);
    let signed = written(&alice, &phone, "web", "hi");
    let url = "/api/orgs/acme/teams/web/messages";
    assert_eq!(send(&alice, url, &signed).await.0, StatusCode::ACCEPTED);
    let (path, _) = break_conversation(&alice, "web");

    // The pass cannot settle the parcel and says so; it is tried again.
    let _ = deliver_due(&alice.node).await;

    assert_eq!(std::fs::read_to_string(&path).unwrap(), BROKEN_CONVERSATION);
}

/// The home node refuses a text the protocol does not take before it keeps anything: over 4,000 characters, a control
/// character other than a line feed or a tab, or a character that reorders how a line reads. 4,000 is taken.
#[tokio::test]
async fn a_text_over_the_limit_or_with_a_control_character_is_refused_and_nothing_is_kept() {
    let (alice, memory, phone) = ready().await;
    for text in [
        "a".repeat(4001),
        "stop\u{1b}[2J".to_owned(),
        "a\u{202e}b".to_owned(),
    ] {
        let signed = written(&alice, &phone, "app", &text);
        let (status, answer) = send(&alice, MESSAGES, &signed).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{text:?}: {answer}");
    }
    assert!(alice.node.store().pending_parcels().unwrap().is_empty());
    deliver_due(&alice.node).await.unwrap();
    assert!(memory.lock().unwrap().messages.is_empty());
    let longest = written(&alice, &phone, "app", &"あ".repeat(4000));
    assert_eq!(
        send(&alice, MESSAGES, &longest).await.0,
        StatusCode::ACCEPTED
    );
}

/// A message's id is one no other parcel of the outbox has: a message under the id of a waiting parcel of another kind
/// is a conflict, never answered as already kept.
#[tokio::test]
async fn a_message_under_the_id_of_another_kind_of_parcel_is_a_conflict() {
    let (alice, _, phone) = ready().await;
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let other = agency_core::outbox::Parcel::new(
        "https://elsewhere.example".into(),
        agency_core::outbox::ParcelBody::Org(Box::new(doc)),
        &alice.node.now_text(),
    );
    alice.node.store().put_parcel(&other).unwrap();
    let mut message = written(&alice, &phone, "app", "Where are we?").body;
    message.id = agency_proto::EnvelopeId::try_from(other.id.clone()).unwrap();
    let signed = Signed::sign(Kind::Message, message, phone.public().device_id(), &phone).unwrap();
    let (status, answer) = send(&alice, MESSAGES, &signed).await;
    assert_eq!(status, StatusCode::CONFLICT, "{answer}");
}

/// The same message sent again while its parcel still waits in the outbox (its team's node does not answer) is answered as
/// on its way, and nothing more is kept: the waiting parcel is this message itself, not something else under its id.
#[tokio::test]
async fn the_same_message_sent_again_while_its_parcel_waits_is_answered_as_queued_and_kept_once() {
    let (alice, _, phone) = ready().await;
    place_web_at(&alice, "http://127.0.0.1:9");
    let signed = written(&alice, &phone, "web", "hi");
    for _ in 0..2 {
        let (status, answer) = send(&alice, "/api/orgs/acme/teams/web/messages", &signed).await;
        assert_eq!(
            (status, answer["outcome"].as_str()),
            (StatusCode::ACCEPTED, Some("queued")),
            "{answer}"
        );
    }
    let waiting = alice.node.store().pending_parcels().unwrap();
    assert_eq!(
        waiting
            .iter()
            .filter(|parcel| parcel.id == signed.body.id.as_str())
            .count(),
        1
    );
    assert_eq!(own_copy(&alice).len(), 1);
}

/// A message under the id of a parcel of another kind that still waits (its node does not answer) is a conflict, and the
/// parcel stays as it was: the waiting parcel is not taken for this message.
#[tokio::test]
async fn a_message_under_the_id_of_a_waiting_parcel_of_another_kind_is_a_conflict() {
    let (alice, _, phone) = ready().await;
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let other = agency_core::outbox::Parcel::new(
        "http://127.0.0.1:9".into(),
        agency_core::outbox::ParcelBody::Org(Box::new(doc)),
        &alice.node.now_text(),
    );
    alice.node.store().put_parcel(&other).unwrap();
    let mut message = written(&alice, &phone, "app", "Where are we?").body;
    message.id = agency_proto::EnvelopeId::try_from(other.id.clone()).unwrap();
    let signed = Signed::sign(Kind::Message, message, phone.public().device_id(), &phone).unwrap();
    let (status, answer) = send(&alice, MESSAGES, &signed).await;
    assert_eq!(status, StatusCode::CONFLICT, "{answer}");
    let waiting = alice.node.store().pending_parcels().unwrap();
    assert!(
        waiting.iter().any(|parcel| parcel.id == other.id
            && matches!(parcel.body, agency_core::outbox::ParcelBody::Org(_))),
        "{waiting:?}"
    );
}
