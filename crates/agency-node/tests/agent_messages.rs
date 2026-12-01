//! Agent messages between teams (agency#1373): an agent of `web` on bob's node writes to an agent of `app` on alice's,
//! and back. The addressee's team's node takes a message only from the node the org definition places the sender's
//! team on, by reading it back from there, and hands it to its runtime; every notice it cannot trust is refused.
mod common;

use agency_core::agent_messages::{
    read_back, send, Outgoing, Sent, SentRecord, SentState, TakenRecord, SENT_PER_TEN_MINUTES,
    TAKEN_PER_HOUR,
};
use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::error::ErrorKind;
use agency_core::outbox::deliver_due;
use agency_core::read_auth::sign_request_for_peer;
use agency_core::routes;
use agency_proto::agent_message::MessageFromAgent;
use agency_proto::EnvelopeId;
use common::talk::{agent, place_web_at, ready, Memory};
use common::{id, joined, memory_runtime, node, Running};
use reqwest::StatusCode;
use serde_json::Value;

/// Alice's node runs `app`, whose runtime offers `author`; bob's runs `web`, whose runtime offers `reviewer`.
async fn two_nodes() -> (Running, Memory, Running, Memory) {
    let (alice, app, _) = ready().await;
    let (runtime, web) = memory_runtime();
    let bob = joined(&alice, node("bob", runtime).await).await;
    bob.node
        .update_config(|config| {
            let command = RuntimeCommand::of(vec!["/nonexistent".into()]);
            config
                .teams
                .push(HostedTeam::new(id("acme"), id("web"), id("alice"), command));
        })
        .unwrap();
    place_web_at(&alice, &bob.url());
    deliver_due(&alice.node).await.unwrap();
    app.lock().unwrap().people = vec![agent("author")];
    web.lock().unwrap().people = vec![agent("reviewer")];
    (alice, app, bob, web)
}

fn review(text: &str) -> Outgoing {
    Outgoing {
        from_team: id("web"),
        from: "reviewer".into(),
        team: id("app"),
        to: "author".into(),
        text: text.into(),
        in_reply_to: None,
    }
}

/// A message an agent of `web` wrote, kept on bob's node as not taken yet, as `send` keeps one before it tells.
fn kept_on(bob: &Running, team: &str, at: &str, n: u8) -> MessageFromAgent {
    let message = MessageFromAgent {
        id: EnvelopeId::from_bytes([n; 16]),
        org: id("acme"),
        team: id(team),
        to: "author".into(),
        from_team: id("web"),
        from: "reviewer".into(),
        text: "Line 40 drops the error.".into(),
        in_reply_to: None,
        at: at.into(),
    };
    let record = SentRecord {
        message: message.clone(),
        state: SentState::Queued,
        reason: None,
    };
    let kept = bob.node.store().agent_messages_sent(&id("acme"));
    bob.node
        .store()
        .save_agent_messages_sent(&id("acme"), &[kept, vec![record]].concat())
        .unwrap();
    message
}

/// The notice `signer`'s node sends alice's node that an agent of `from_team` wrote `id` to an agent of `app`.
async fn notice(
    signer: &Running,
    alice: &Running,
    from_team: &str,
    id_: &EnvelopeId,
) -> (StatusCode, Value) {
    let path = routes::agent_notice(&id("acme"), &id("app"), &id(from_team), id_);
    let auth = sign_request_for_peer(&signer.node, &id("acme"), &alice.url(), "POST", &path);
    let mut request = reqwest::Client::new().post(format!("{}{path}", alice.url()));
    for (name, value) in agency_adapters::peers::read_headers(&auth) {
        request = request.header(name, value);
    }
    common::body(request.send().await.unwrap()).await
}

/// A millisecond later on both nodes: a signed read made again at the same instant is a copy, which is refused.
fn tick(nodes: &[&Running]) {
    for running in nodes {
        running
            .clock
            .advance(agency_proto::clock::Duration::milliseconds(1));
    }
}

fn sent_state(bob: &Running, message: &EnvelopeId) -> SentState {
    bob.node
        .store()
        .agent_messages_sent(&id("acme"))
        .into_iter()
        .find(|record| &record.message.id == message)
        .unwrap()
        .state
}

#[tokio::test]
async fn a_reviewer_on_one_node_reaches_the_author_on_another() {
    let (alice, app, bob, _) = two_nodes().await;
    let sent = send(
        &bob.node,
        &id("acme"),
        review("Line 40 drops the error. Can you fix it?"),
    )
    .await
    .unwrap();
    let Sent::Taken(message) = sent else {
        panic!("taken: {sent:?}")
    };

    let handed = app.lock().unwrap().agent_messages.clone();
    assert_eq!(handed.len(), 1);
    let taken = &handed[0].message;
    assert_eq!(
        (
            &taken.id,
            taken.from_team.as_str(),
            taken.from.as_str(),
            taken.to.as_str()
        ),
        (&message, "web", "reviewer", "author")
    );
    assert_eq!(taken.text, "Line 40 drops the error. Can you fix it?");
    assert_eq!(
        Some(handed[0].expires_at.as_str().to_owned()),
        taken.expires_at().map(agency_proto::clock::format)
    );
    assert_eq!(sent_state(&bob, &message), SentState::Taken);
    let path = routes::agent_message(&id("acme"), &id("web"), &message);
    tick(&[&alice, &bob]);
    let auth = sign_request_for_peer(&alice.node, &id("acme"), &bob.url(), "GET", &path);
    let again = read_back(&bob.node, &id("acme"), &id("web"), &message, &auth);
    assert_eq!(
        again.unwrap_err().kind,
        ErrorKind::NotFound,
        "taken: not given back again"
    );
    let taken_here: Vec<TakenRecord> = alice
        .node
        .store()
        .agent_messages_taken(&id("acme"), &id("app"));
    assert_eq!((taken_here.len(), taken_here[0].is_refused), (1, false));
}

#[tokio::test]
async fn the_author_answers_the_same_way_naming_the_message() {
    let (alice, _, bob, web) = two_nodes().await;
    let Sent::Taken(asked) = send(&bob.node, &id("acme"), review("Can you fix it?"))
        .await
        .unwrap()
    else {
        panic!("taken")
    };
    let answer = Outgoing {
        from_team: id("app"),
        from: "author".into(),
        team: id("web"),
        to: "reviewer".into(),
        text: "Fixed in the next commit.".into(),
        in_reply_to: Some(asked.clone()),
    };
    assert!(matches!(
        send(&alice.node, &id("acme"), answer).await.unwrap(),
        Sent::Taken(_)
    ));
    let handed = web.lock().unwrap().agent_messages.clone();
    assert_eq!(handed.len(), 1);
    assert_eq!(handed[0].message.in_reply_to, Some(asked));
    assert_eq!(handed[0].message.from_team.as_str(), "app");
}

#[tokio::test]
async fn a_notice_is_taken_only_for_what_the_senders_team_node_gives_back() {
    let (alice, app, bob, _) = two_nodes().await;
    let now = bob.node.now_text();
    let kept = kept_on(&bob, "app", &now, 7);
    // Told by a member whose node does not run web, of an id bob's node never wrote: alice reads it back from web's
    // node, which holds no such message.
    let forged = EnvelopeId::from_bytes([9; 16]);
    let (status, said) = notice(&alice, &alice, "web", &forged).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{said}");
    // A message of web's named as app's own.
    let (status, _) = notice(&bob, &alice, "app", &kept.id).await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "the sender's team is the addressee's own"
    );
    assert!(app.lock().unwrap().agent_messages.is_empty());
    assert!(!alice.node.store().is_message_taken(&forged));

    let (status, said) = notice(&bob, &alice, "web", &kept.id).await;
    assert_eq!(
        (status, said["taken"].as_bool()),
        (StatusCode::OK, Some(true)),
        "{said}"
    );
    tick(&[&alice, &bob]);
    let (status, said) = notice(&bob, &alice, "web", &kept.id).await;
    assert_eq!(
        (status, said["duplicate"].as_bool()),
        (StatusCode::OK, Some(true)),
        "a copy: {said}"
    );
    assert_eq!(app.lock().unwrap().agent_messages.len(), 1, "handed once");
}

#[tokio::test]
async fn a_message_written_to_another_team_is_not_taken_by_this_one() {
    let (alice, app, bob, _) = two_nodes().await;
    let now = bob.node.now_text();
    let elsewhere = kept_on(&bob, "ops", &now, 8);
    let (status, said) = notice(&bob, &alice, "web", &elsewhere.id).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(app.lock().unwrap().agent_messages.is_empty());
}

#[tokio::test]
async fn an_unsigned_or_strangers_notice_is_the_404_of_every_route() {
    let (alice, app, bob, _) = two_nodes().await;
    let now = bob.node.now_text();
    let kept = kept_on(&bob, "app", &now, 10);
    let path = routes::agent_notice(&id("acme"), &id("app"), &id("web"), &kept.id);
    let unsigned = reqwest::Client::new().post(format!("{}{path}", alice.url()));
    let (status, said) = common::body(unsigned.send().await.unwrap()).await;
    assert_eq!(
        (status, said["error"].as_str()),
        (StatusCode::NOT_FOUND, Some("not found"))
    );
    let stranger = node("mallory", memory_runtime().0).await;
    let (status, said) = notice(&stranger, &alice, "web", &kept.id).await;
    assert_eq!(
        (status, said["error"].as_str()),
        (StatusCode::NOT_FOUND, Some("not found"))
    );
    assert!(app.lock().unwrap().agent_messages.is_empty());
}

#[tokio::test]
async fn the_sender_gives_back_only_a_fresh_message_it_still_waits_on() {
    let (alice, _, bob, _) = two_nodes().await;
    let fresh = kept_on(&bob, "app", &bob.node.now_text(), 11);
    let old = agency_proto::clock::format(bob.node.now() - agency_proto::clock::Duration::hours(2));
    let stale = kept_on(&bob, "app", &old, 12);
    let read = |message: &MessageFromAgent| {
        let path = routes::agent_message(&id("acme"), &id("web"), &message.id);
        let auth = sign_request_for_peer(&alice.node, &id("acme"), &bob.url(), "GET", &path);
        read_back(&bob.node, &id("acme"), &id("web"), &message.id, &auth)
    };
    assert_eq!(read(&fresh).unwrap(), fresh);
    tick(&[&alice, &bob]);
    assert_eq!(read(&fresh).unwrap(), fresh, "given back while it waits");
    assert_eq!(
        read(&stale).unwrap_err().kind,
        ErrorKind::NotFound,
        "expired"
    );
    // Alice's node reads it back as the reads above did: a millisecond later, or it is their copy.
    tick(&[&alice, &bob]);
    let (status, _) = notice(&bob, &alice, "web", &stale.id).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = notice(&bob, &alice, "web", &fresh.id).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        read(&fresh).unwrap_err().kind,
        ErrorKind::NotFound,
        "taken: not given back again"
    );
    let path = routes::agent_message(&id("acme"), &id("web"), &fresh.id);
    let for_get = sign_request_for_peer(&alice.node, &id("acme"), &bob.url(), "POST", &path);
    assert_eq!(
        read_back(&bob.node, &id("acme"), &id("web"), &fresh.id, &for_get)
            .unwrap_err()
            .kind,
        ErrorKind::NotFound,
        "a POST's signature reads nothing"
    );
}

#[tokio::test]
async fn an_agent_the_runtime_does_not_offer_or_a_harness_without_the_op_refuses_it() {
    let (alice, app, bob, _) = two_nodes().await;
    let nobody = Outgoing {
        to: "nobody".into(),
        ..review("hi")
    };
    let refused = send(&bob.node, &id("acme"), nobody).await.unwrap_err();
    assert_eq!(refused.kind, ErrorKind::NotFound, "{}", refused.message);
    app.lock().unwrap().takes_no_agent_ops = true;
    let refused = send(&bob.node, &id("acme"), review("hi"))
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::NotFound);
    assert!(
        refused.message.contains("takes no agent messages"),
        "{}",
        refused.message
    );
    let kept = bob.node.store().agent_messages_sent(&id("acme"));
    assert!(kept.iter().all(|record| record.state == SentState::Refused));
    let taken = alice
        .node
        .store()
        .agent_messages_taken(&id("acme"), &id("app"));
    assert_eq!(
        taken
            .iter()
            .map(|record| record.is_refused)
            .collect::<Vec<_>>(),
        [true]
    );
}

#[tokio::test]
async fn an_agent_of_the_same_team_is_written_to_through_its_harness() {
    let (_, _, bob, _) = two_nodes().await;
    let own = Outgoing {
        team: id("web"),
        to: "reviewer".into(),
        ..review("hi")
    };
    let refused = send(&bob.node, &id("acme"), own).await.unwrap_err();
    assert_eq!(refused.kind, ErrorKind::BadRequest);
}

#[tokio::test]
async fn a_sender_writes_at_most_its_rate_in_ten_minutes() {
    let (alice, app, bob, _) = two_nodes().await;
    for n in 0..SENT_PER_TEN_MINUTES {
        let sent = send(&bob.node, &id("acme"), review(&format!("finding {n}"))).await;
        assert!(matches!(sent, Ok(Sent::Taken(_))), "{n}: {sent:?}");
    }
    let refused = send(&bob.node, &id("acme"), review("one more"))
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::TooMany);
    let other = Outgoing {
        from: "lead".into(),
        ..review("another agent of web")
    };
    assert!(matches!(
        send(&bob.node, &id("acme"), other).await,
        Ok(Sent::Taken(_))
    ));
    for running in [&alice, &bob] {
        running
            .clock
            .advance(agency_proto::clock::Duration::minutes(10));
    }
    assert!(matches!(
        send(&bob.node, &id("acme"), review("later")).await,
        Ok(Sent::Taken(_))
    ));
    assert_eq!(
        app.lock().unwrap().agent_messages.len(),
        SENT_PER_TEN_MINUTES + 2
    );
}

#[tokio::test]
async fn an_addressee_takes_at_most_its_rate_in_an_hour() {
    let (alice, app, bob, _) = two_nodes().await;
    let now = alice.node.now_text();
    let full: Vec<TakenRecord> = (0..TAKEN_PER_HOUR)
        .map(|n| TakenRecord {
            id: EnvelopeId::from_bytes([u8::try_from(n).unwrap() + 100; 16]),
            taken_at: now.clone(),
            from_team: id("web"),
            from: format!("agent-{n}"),
            to: "author".into(),
            is_refused: false,
        })
        .collect();
    alice
        .node
        .store()
        .save_agent_messages_taken(&id("acme"), &id("app"), &full)
        .unwrap();
    let refused = send(&bob.node, &id("acme"), review("hi"))
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::TooMany, "{}", refused.message);
    assert!(app.lock().unwrap().agent_messages.is_empty());
    let taken = alice
        .node
        .store()
        .agent_messages_taken(&id("acme"), &id("app"));
    assert_eq!(taken.len(), TAKEN_PER_HOUR);
}

#[tokio::test]
async fn a_message_the_senders_node_dates_ahead_is_refused_whatever_it_serves() {
    let (alice, app, bob, _) = two_nodes().await;
    // A node may serve what it likes under its own team: a time two hours ahead would make a message live three.
    let ahead =
        agency_proto::clock::format(bob.node.now() + agency_proto::clock::Duration::hours(2));
    let kept = kept_on(&bob, "app", &ahead, 13);
    let (status, said) = notice(&bob, &alice, "web", &kept.id).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(app.lock().unwrap().agent_messages.is_empty());
}

#[tokio::test]
async fn a_notice_told_again_after_the_message_was_taken_is_a_duplicate() {
    let (alice, app, bob, _) = two_nodes().await;
    let Sent::Taken(message) = send(&bob.node, &id("acme"), review("hi")).await.unwrap() else {
        panic!("taken")
    };
    tick(&[&alice, &bob]);
    // Bob's node gives it back no more, so only the id alice's node took answers the copy.
    let (status, said) = notice(&bob, &alice, "web", &message).await;
    assert_eq!(
        (status, said["duplicate"].as_bool()),
        (StatusCode::OK, Some(true)),
        "{said}"
    );
    assert_eq!(app.lock().unwrap().agent_messages.len(), 1);
}
