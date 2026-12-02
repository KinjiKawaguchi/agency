//! The copy of the agent messages for the org's root (agency#1373): each node keeps what its teams' agents wrote and
//! took, with the text, for 7 days, and gives a team's copy to a signed read by the root's account only. Alice is the
//! root; bob is a member whose node runs `web`.
mod common;

use agency_core::agent_messages::{
    send, CopiedMessage, Outgoing, Sent, TakenRecord, COPIES_PER_READ, TAKEN_PER_TEAM_PER_HOUR,
};
use agency_core::read_auth::sign_request_for_peer;
use agency_core::routes;
use agency_proto::agent_message::MessageFromAgent;
use agency_proto::clock::Duration;
use agency_proto::EnvelopeId;
use common::talk::two_teams;
use common::{id, Running};
use reqwest::StatusCode;
use serde_json::Value;

fn written(from_team: &str, from: &str, text: &str) -> Outgoing {
    Outgoing {
        from_team: id(from_team),
        from: from.into(),
        team: id("app"),
        to: "author".into(),
        text: text.into(),
        in_reply_to: None,
    }
}

/// `reader`'s node reads the copy of `team` on `host`'s node, signed by its account.
async fn read(reader: &Running, host: &Running, team: &str) -> (StatusCode, Value) {
    for running in [reader, host] {
        running.clock.advance(Duration::milliseconds(1));
    }
    let path = routes::agent_message_copies(&id("acme"), &id(team));
    let auth = sign_request_for_peer(&reader.node, &id("acme"), &host.url(), "GET", &path);
    let mut request = reqwest::Client::new().get(format!("{}{path}", host.url()));
    for (name, value) in agency_adapters::peers::read_headers(&auth) {
        request = request.header(name, value);
    }
    common::body(request.send().await.unwrap()).await
}

fn copies(said: Value) -> Vec<CopiedMessage> {
    serde_json::from_value(said).unwrap()
}

async fn taken(sender: &Running, outgoing: Outgoing) -> EnvelopeId {
    match send(&sender.node, &id("acme"), outgoing).await.unwrap() {
        Sent::Taken(message) => message,
        queued => panic!("taken: {queued:?}"),
    }
}

/// `ops`, a second team on alice's node.
fn add_ops(alice: &Running) {
    alice
        .node
        .update_config(|config| {
            let command = agency_core::config::RuntimeCommand::of(vec!["/nonexistent".into()]);
            config.teams.push(agency_core::config::HostedTeam::new(
                id("acme"),
                id("ops"),
                id("alice"),
                command,
            ));
        })
        .unwrap();
    let ops = agency_proto::org::TeamPlace::new(id("ops"), "Ops", alice.url());
    agency_core::orgs::add_team(&alice.node, &id("acme"), ops).unwrap();
}

#[tokio::test]
async fn the_root_reads_what_each_team_wrote_and_took_with_its_text() {
    let (alice, _, bob, _) = two_teams().await;
    let message = taken(&bob, written("web", "reviewer", "Line 40 drops the error.")).await;

    let (status, said) = read(&alice, &bob, "web").await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let wrote = copies(said);
    assert_eq!(wrote.len(), 1);
    assert_eq!(wrote[0].message.id, message);
    assert_eq!(wrote[0].message.text, "Line 40 drops the error.");
    assert_eq!(wrote[0].taken_at, None, "the sender's node did not take it");

    let (status, said) = read(&alice, &alice, "app").await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let took = copies(said);
    assert_eq!(took.len(), 1);
    assert_eq!(took[0].message, wrote[0].message);
    assert!(took[0].taken_at.is_some(), "app's runtime took it");
}

#[tokio::test]
async fn no_one_but_the_root_reads_a_copy() {
    let (alice, _, bob, _) = two_teams().await;
    taken(&bob, written("web", "reviewer", "Line 40 drops the error.")).await;
    let not_found = (StatusCode::NOT_FOUND, Some("not found"));

    let (status, said) = read(&bob, &alice, "app").await;
    assert_eq!((status, said["error"].as_str()), not_found, "a member");
    let (status, said) = read(&bob, &bob, "web").await;
    assert_eq!(
        (status, said["error"].as_str()),
        not_found,
        "a member on their own node"
    );
    let (status, said) = read(&alice, &bob, "app").await;
    assert_eq!(
        (status, said["error"].as_str()),
        not_found,
        "a team that does not run there"
    );
    let path = routes::agent_message_copies(&id("acme"), &id("web"));
    let unsigned = reqwest::Client::new().get(format!("{}{path}", bob.url()));
    let (status, said) = common::body(unsigned.send().await.unwrap()).await;
    assert_eq!((status, said["error"].as_str()), not_found, "unsigned");
}

#[tokio::test]
async fn a_message_between_two_teams_of_one_node_is_one_entry_taken() {
    let (alice, _, _bob, _) = two_teams().await;
    add_ops(&alice);
    let message = taken(&alice, written("ops", "planner", "Deploy at noon?")).await;

    let kept = alice.node.store().agent_message_copies(&id("acme"));
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].message.id, message);
    assert!(kept[0].taken_at.is_some());
    for team in ["ops", "app"] {
        let (status, said) = read(&alice, &alice, team).await;
        assert_eq!(status, StatusCode::OK, "{said}");
        assert_eq!(copies(said), kept, "{team}");
    }
}

#[tokio::test]
async fn a_message_its_addressee_has_not_taken_is_only_in_the_senders_copy() {
    let (alice, _, _bob, _) = two_teams().await;
    add_ops(&alice);
    // app's author took ops' share of the hour already, so the message waits.
    let full: Vec<TakenRecord> = (0..TAKEN_PER_TEAM_PER_HOUR)
        .map(|k| TakenRecord {
            id: EnvelopeId::from_bytes([u8::try_from(k).unwrap() + 40; 16]),
            taken_at: alice.node.now_text(),
            from_team: id("ops"),
            from: "planner".into(),
            to: "author".into(),
            is_refused: false,
            is_handed: true,
        })
        .collect();
    alice
        .node
        .store()
        .save_agent_messages_taken(&id("acme"), &id("app"), &full)
        .unwrap();
    let sent = send(
        &alice.node,
        &id("acme"),
        written("ops", "planner", "Deploy at noon?"),
    )
    .await;
    assert!(matches!(sent, Ok(Sent::Queued(_))), "{sent:?}");

    let (status, said) = read(&alice, &alice, "ops").await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(copies(said).len(), 1);
    let (status, said) = read(&alice, &alice, "app").await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(copies(said), [], "app's agents took nothing");
}

/// A copy of what `web`'s reviewer wrote at `at`.
fn copied(n: usize, at: &str) -> CopiedMessage {
    let bytes = u16::try_from(n).unwrap().to_be_bytes();
    let mut id_bytes = [7; 16];
    id_bytes[..2].copy_from_slice(&bytes);
    CopiedMessage {
        message: MessageFromAgent {
            id: EnvelopeId::from_bytes(id_bytes),
            org: id("acme"),
            team: id("app"),
            to: "author".into(),
            from_team: id("web"),
            from: "reviewer".into(),
            text: format!("note {n}"),
            in_reply_to: None,
            at: at.into(),
        },
        taken_at: None,
    }
}

#[tokio::test]
async fn a_copy_is_kept_seven_days_and_a_read_gives_the_newest() {
    let (alice, _, bob, _) = two_teams().await;
    let now = bob.node.now();
    let week_and_a_second =
        agency_proto::clock::format(now - Duration::days(7) - Duration::seconds(1));
    let week = agency_proto::clock::format(now - Duration::days(7) + Duration::seconds(1));
    let older: Vec<CopiedMessage> = (0..=COPIES_PER_READ)
        .map(|n| copied(n, if n == 0 { &week_and_a_second } else { &week }))
        .collect();
    bob.node
        .store()
        .save_agent_message_copies(&id("acme"), &older)
        .unwrap();

    let (status, said) = read(&alice, &bob, "web").await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(
        copies(said),
        older[1..].to_vec(),
        "the newest 200, oldest first"
    );

    let message = taken(&bob, written("web", "reviewer", "One more.")).await;
    let kept = bob.node.store().agent_message_copies(&id("acme"));
    assert_eq!(
        kept.len(),
        COPIES_PER_READ + 1,
        "the one past its week is gone"
    );
    assert_eq!(kept[0], older[1]);
    assert_eq!(kept[COPIES_PER_READ].message.id, message);
}
