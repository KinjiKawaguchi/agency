//! Agent messages between teams (agency#1373): an agent of `web` on bob's node writes to an agent of `app` on alice's,
//! and back. The addressee's team's node takes a message only from the node the org definition places the sender's
//! team on, by reading it back from there, and hands it to its runtime; every notice it cannot trust is refused.
mod common;

use agency_adapters::memory::AgentMessageGate;
use agency_core::agent_messages::{
    read_back, send, Outgoing, Sent, SentRecord, SentState, TakenRecord, SENT_PER_TEN_MINUTES,
    TAKEN_PER_TEAM_PER_HOUR,
};
use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::error::ErrorKind;
use agency_core::read_auth::sign_request_for_peer;
use agency_core::routes;
use agency_proto::agent_message::MessageFromAgent;
use agency_proto::EnvelopeId;
use common::talk::{agent, place_web_at, ready, two_teams};
use common::{id, memory_runtime, node, Running};
use reqwest::StatusCode;
use serde_json::Value;
use std::sync::{Arc, Mutex};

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
        agent_key: None,
        message: message.clone(),
        state: SentState::Queued,
        reason: None,
        told_at: None,
        tries: 0,
    };
    let kept = bob.node.store().agent_messages_sent(&id("acme")).unwrap();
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
    let auth =
        sign_request_for_peer(&signer.node, &id("acme"), &alice.url(), "POST", &path).unwrap();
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
        .unwrap()
        .into_iter()
        .find(|record| &record.message.id == message)
        .unwrap()
        .state
}

#[tokio::test]
async fn a_reviewer_on_one_node_reaches_the_author_on_another() {
    let (alice, app, bob, _) = two_teams().await;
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
    let auth = sign_request_for_peer(&alice.node, &id("acme"), &bob.url(), "GET", &path).unwrap();
    let again = read_back(&bob.node, &id("acme"), &id("web"), &message, &auth);
    assert_eq!(
        again.unwrap_err().kind,
        ErrorKind::NotFound,
        "taken: not given back again"
    );
    let taken_here: Vec<TakenRecord> = alice
        .node
        .store()
        .agent_messages_taken(&id("acme"), &id("app"))
        .unwrap();
    assert_eq!((taken_here.len(), taken_here[0].is_refused), (1, false));
}

#[tokio::test]
async fn the_author_answers_the_same_way_naming_the_message() {
    let (alice, _, bob, web) = two_teams().await;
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
    let (alice, app, bob, _) = two_teams().await;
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
    assert!(!alice.node.store().is_message_taken(&forged).unwrap());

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
    let (alice, app, bob, _) = two_teams().await;
    let now = bob.node.now_text();
    let elsewhere = kept_on(&bob, "ops", &now, 8);
    let (status, said) = notice(&bob, &alice, "web", &elsewhere.id).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(app.lock().unwrap().agent_messages.is_empty());
}

#[tokio::test]
async fn a_message_read_back_from_a_name_the_runtime_keeps_is_not_taken() {
    let (alice, app, bob, _) = two_teams().await;
    let now = bob.node.now_text();
    let kept = kept_on(&bob, "app", &now, 12);
    let posing: Vec<SentRecord> = bob
        .node
        .store()
        .agent_messages_sent(&id("acme"))
        .unwrap()
        .into_iter()
        .map(|mut record| {
            record.message.from = "owner".into();
            record
        })
        .collect();
    bob.node
        .store()
        .save_agent_messages_sent(&id("acme"), &posing)
        .unwrap();
    let (status, said) = notice(&bob, &alice, "web", &kept.id).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(app.lock().unwrap().agent_messages.is_empty());
}

#[tokio::test]
async fn an_unsigned_or_strangers_notice_is_the_404_of_every_route() {
    let (alice, app, bob, _) = two_teams().await;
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
    let (alice, _, bob, _) = two_teams().await;
    let fresh = kept_on(&bob, "app", &bob.node.now_text(), 11);
    let old = agency_proto::clock::format(bob.node.now() - agency_proto::clock::Duration::hours(2));
    let stale = kept_on(&bob, "app", &old, 12);
    let read = |message: &MessageFromAgent| {
        let path = routes::agent_message(&id("acme"), &id("web"), &message.id);
        let auth =
            sign_request_for_peer(&alice.node, &id("acme"), &bob.url(), "GET", &path).unwrap();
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
    let for_get =
        sign_request_for_peer(&alice.node, &id("acme"), &bob.url(), "POST", &path).unwrap();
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
    let (alice, app, bob, _) = two_teams().await;
    let nobody = Outgoing {
        to: "nobody".into(),
        ..review("hi")
    };
    let refused = send(&bob.node, &id("acme"), nobody).await.unwrap_err();
    assert_eq!(
        (refused.kind, refused.message.as_str()),
        (
            ErrorKind::NotFound,
            "team app has no agent nobody that takes agent messages"
        )
    );
    app.lock().unwrap().takes_no_agent_ops = true;
    let refused = send(&bob.node, &id("acme"), review("hi"))
        .await
        .unwrap_err();
    // The sender's node says it in its own words, never in the addressee's node's.
    assert_eq!(
        (refused.kind, refused.message.as_str()),
        (
            ErrorKind::NotFound,
            "team app has no agent author that takes agent messages"
        )
    );
    let kept = bob.node.store().agent_messages_sent(&id("acme")).unwrap();
    assert!(kept.iter().all(|record| record.state == SentState::Refused));
    let taken = alice
        .node
        .store()
        .agent_messages_taken(&id("acme"), &id("app"))
        .unwrap();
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
    let (_, _, bob, _) = two_teams().await;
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
    let (alice, app, bob, _) = two_teams().await;
    // A second agent of app, so that what follows the first 30 is not held back by author's share from web.
    app.lock().unwrap().people = vec![agent("author"), agent("editor")];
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
        to: "editor".into(),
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
    let later = Outgoing {
        to: "editor".into(),
        ..review("later")
    };
    assert!(matches!(
        send(&bob.node, &id("acme"), later).await,
        Ok(Sent::Taken(_))
    ));
    assert_eq!(
        app.lock().unwrap().agent_messages.len(),
        SENT_PER_TEN_MINUTES + 2
    );
}

#[tokio::test]
async fn an_addressee_takes_at_most_its_share_from_one_team_and_the_rest_waits() {
    let (alice, app, bob, _) = two_teams().await;
    let full = taken_for(
        "web",
        "author",
        &alice.node.now_text(),
        TAKEN_PER_TEAM_PER_HOUR,
    );
    alice
        .node
        .store()
        .save_agent_messages_taken(&id("acme"), &id("app"), &full)
        .unwrap();
    let sent = send(&bob.node, &id("acme"), review("hi")).await.unwrap();
    let Sent::Queued(message) = sent else {
        panic!("queued, to be told again: {sent:?}")
    };
    assert_eq!(sent_state(&bob, &message), SentState::Queued);
    assert!(app.lock().unwrap().agent_messages.is_empty());
    let taken = alice
        .node
        .store()
        .agent_messages_taken(&id("acme"), &id("app"))
        .unwrap();
    assert_eq!(taken.len(), TAKEN_PER_TEAM_PER_HOUR);
}

#[tokio::test]
async fn a_message_the_senders_node_dates_ahead_is_refused_whatever_it_serves() {
    let (alice, app, bob, _) = two_teams().await;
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
    let (alice, app, bob, _) = two_teams().await;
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

#[tokio::test]
async fn a_record_of_taken_messages_that_cannot_be_read_takes_no_copy_and_is_not_written_over() {
    let (alice, app, bob, _) = two_teams().await;
    let Sent::Taken(message) = send(&bob.node, &id("acme"), review("hi")).await.unwrap() else {
        panic!("taken")
    };
    tick(&[&alice, &bob]);
    let path = alice.data_dir().join("messages-taken.json");
    let good = std::fs::read_to_string(&path).unwrap();
    let broken = "{ not a record of ids";
    std::fs::write(&path, broken).unwrap();

    let (status, said) = notice(&bob, &alice, "web", &message).await;
    assert_eq!(
        status,
        StatusCode::SERVICE_UNAVAILABLE,
        "a copy is not taken as a first one: {said}"
    );
    tick(&[&alice, &bob]);
    let other = send(&bob.node, &id("acme"), review("and this"))
        .await
        .unwrap();
    assert!(
        matches!(other, Sent::Queued(_)),
        "the addressee's node refused it, so it waits: {other:?}"
    );

    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        broken,
        "the file is as it was"
    );
    assert_eq!(
        app.lock().unwrap().agent_messages.len(),
        1,
        "nothing was handed again"
    );

    std::fs::write(&path, good).unwrap();
    tick(&[&alice, &bob]);
    let (status, said) = notice(&bob, &alice, "web", &message).await;
    assert_eq!(
        (status, said["duplicate"].as_bool()),
        (StatusCode::OK, Some(true)),
        "{said}"
    );
}

/// A node at the address the definition gives `web` that answers every read with what `serves` holds, whatever it is
/// asked.
async fn serving() -> (String, Arc<Mutex<String>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let serves = Arc::new(Mutex::new(String::new()));
    let held = serves.clone();
    let app = axum::Router::new().fallback(move || {
        let body = held.lock().unwrap().clone();
        async move { ([("content-type", "application/json")], body) }
    });
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (url, serves)
}

#[tokio::test]
async fn a_message_read_back_that_differs_from_the_notice_in_one_field_is_refused() {
    let named = EnvelopeId::from_bytes([21; 16]);
    let (alice, app, _) = ready().await;
    app.lock().unwrap().people = vec![agent("author")];
    // Alice's node also runs a team `app` of another org, with the same runtime: a message of that org taken here
    // would reach it, so a missing org check shows as a message handed over, not only as another status.
    alice
        .node
        .update_config(|config| {
            let command = RuntimeCommand::of(vec!["/nonexistent".into()]);
            config.teams.push(HostedTeam::new(
                id("other"),
                id("app"),
                id("alice"),
                command,
            ));
        })
        .unwrap();
    let (url, serves) = serving().await;
    place_web_at(&alice, &url);
    let exact = MessageFromAgent {
        id: named.clone(),
        org: id("acme"),
        team: id("app"),
        to: "author".into(),
        from_team: id("web"),
        from: "reviewer".into(),
        text: "Line 40 drops the error.".into(),
        in_reply_to: None,
        at: alice.node.now_text(),
    };
    let differing = [
        (
            "id",
            MessageFromAgent {
                id: EnvelopeId::from_bytes([22; 16]),
                ..exact.clone()
            },
        ),
        (
            "org",
            MessageFromAgent {
                org: id("other"),
                ..exact.clone()
            },
        ),
        (
            "team",
            MessageFromAgent {
                team: id("ops"),
                ..exact.clone()
            },
        ),
        (
            "fromTeam",
            MessageFromAgent {
                from_team: id("ops"),
                ..exact.clone()
            },
        ),
    ];
    for (field, served) in differing {
        *serves.lock().unwrap() = serde_json::to_string(&served).unwrap();
        tick(&[&alice]);
        let (status, said) = notice(&alice, &alice, "web", &named).await;
        assert_eq!(
            (status, said["error"].as_str()),
            (
                StatusCode::BAD_REQUEST,
                Some("the agent message the sender's node gave back is not the one named")
            ),
            "{field}"
        );
        assert!(app.lock().unwrap().agent_messages.is_empty(), "{field}");
        assert!(
            !alice.node.store().is_message_taken(&named).unwrap(),
            "{field}"
        );
    }
    // The same node serving the message the notice names is taken: the refusals above are the one field's.
    *serves.lock().unwrap() = serde_json::to_string(&exact).unwrap();
    tick(&[&alice]);
    let (status, said) = notice(&alice, &alice, "web", &named).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(app.lock().unwrap().agent_messages.len(), 1);
}

#[tokio::test]
async fn a_runtime_that_cannot_take_it_now_lets_the_id_go_so_a_new_notice_is_taken() {
    let (alice, app, bob, _) = two_teams().await;
    app.lock().unwrap().refuses_agent_op = Some(agency_proto::runtime::RuntimeError {
        status: 503,
        message: "busy".into(),
    });
    let Sent::Queued(message) = send(&bob.node, &id("acme"), review("hi")).await.unwrap() else {
        panic!("queued while the runtime cannot take it")
    };
    assert!(
        !alice.node.store().is_message_taken(&message).unwrap(),
        "the id is let go"
    );
    assert_eq!(sent_state(&bob, &message), SentState::Queued);
    app.lock().unwrap().refuses_agent_op = None;
    tick(&[&alice, &bob]);
    let (status, said) = notice(&bob, &alice, "web", &message).await;
    assert_eq!(
        (status, said["taken"].as_bool()),
        (StatusCode::OK, Some(true)),
        "{said}"
    );
    let handed = app.lock().unwrap().agent_messages.clone();
    assert_eq!(
        handed.iter().map(|one| &one.message.id).collect::<Vec<_>>(),
        [&message]
    );
}

/// `n` agent messages alice's node took for `to` at `taken_at`, from distinct senders of `from_team`.
fn taken_for(from_team: &str, to: &str, taken_at: &str, n: usize) -> Vec<TakenRecord> {
    (0..n)
        .map(|k| TakenRecord {
            id: EnvelopeId::from_bytes([u8::try_from(k).unwrap() + 100; 16]),
            taken_at: taken_at.into(),
            from_team: id(from_team),
            from: format!("agent-{k}"),
            to: to.into(),
            is_refused: false,
            is_handed: true,
            at: None,
            text_sha256: None,
        })
        .collect()
}

#[tokio::test]
async fn the_addressees_rate_counts_its_own_messages_from_the_team_of_the_last_hour_only() {
    let (alice, app, bob, _) = two_teams().await;
    let now = alice.node.now();
    let an_hour_and_two_minutes_ago =
        agency_proto::clock::format(now - agency_proto::clock::Duration::minutes(62));
    let kept = [
        taken_for(
            "web",
            "lead",
            &alice.node.now_text(),
            TAKEN_PER_TEAM_PER_HOUR,
        ),
        taken_for(
            "web",
            "author",
            &an_hour_and_two_minutes_ago,
            TAKEN_PER_TEAM_PER_HOUR,
        ),
        taken_for(
            "ops",
            "author",
            &alice.node.now_text(),
            TAKEN_PER_TEAM_PER_HOUR,
        ),
    ]
    .concat();
    alice
        .node
        .store()
        .save_agent_messages_taken(&id("acme"), &id("app"), &kept)
        .unwrap();
    let sent = send(&bob.node, &id("acme"), review("hi")).await;
    assert!(matches!(sent, Ok(Sent::Taken(_))), "{sent:?}");
    assert_eq!(app.lock().unwrap().agent_messages.len(), 1);
}

#[tokio::test]
async fn the_senders_rate_is_its_own_teams_and_a_team_elsewhere_sends_nothing() {
    // Alice's node is kept running: `_` would drop it before bob's node tells it.
    let (_alice, app, bob, _) = two_teams().await;
    let now = bob.node.now_text();
    let of_another_team: Vec<SentRecord> = (0..SENT_PER_TEN_MINUTES)
        .map(|k| SentRecord {
            agent_key: None,
            message: MessageFromAgent {
                id: EnvelopeId::from_bytes([u8::try_from(k).unwrap() + 150; 16]),
                org: id("acme"),
                team: id("app"),
                to: "author".into(),
                from_team: id("ops"),
                from: "reviewer".into(),
                text: "hi".into(),
                in_reply_to: None,
                at: now.clone(),
            },
            state: SentState::Taken,
            reason: None,
            told_at: None,
            tries: 0,
        })
        .collect();
    bob.node
        .store()
        .save_agent_messages_sent(&id("acme"), &of_another_team)
        .unwrap();
    let sent = send(&bob.node, &id("acme"), review("hi")).await;
    assert!(
        matches!(sent, Ok(Sent::Taken(_))),
        "the reviewer of ops is another: {sent:?}"
    );

    // As a team bob's node does not run, to alice's author: refused before anything is kept or told.
    let elsewhere = Outgoing {
        from_team: id("ops"),
        ..review("hi")
    };
    let refused = send(&bob.node, &id("acme"), elsewhere).await.unwrap_err();
    assert_eq!(
        (refused.kind, refused.message.as_str()),
        (ErrorKind::NotFound, "team ops does not run on this node")
    );
    let kept = bob.node.store().agent_messages_sent(&id("acme")).unwrap();
    assert_eq!(kept.len(), SENT_PER_TEN_MINUTES + 1, "nothing kept for ops");
    assert_eq!(app.lock().unwrap().agent_messages.len(), 1);
}

#[tokio::test]
async fn the_sender_gives_back_only_what_a_team_it_runs_wrote() {
    let (alice, _, bob, _) = two_teams().await;
    // A message of ops, a team bob's node does not run (it left, say), still in the log.
    let mut of_ops = kept_on(&bob, "app", &bob.node.now_text(), 30);
    of_ops.from_team = id("ops");
    let record = SentRecord {
        agent_key: None,
        message: of_ops.clone(),
        state: SentState::Queued,
        reason: None,
        told_at: None,
        tries: 0,
    };
    bob.node
        .store()
        .save_agent_messages_sent(&id("acme"), &[record])
        .unwrap();
    for (team, what) in [("ops", "a team not run here"), ("web", "asked as web's")] {
        let path = routes::agent_message(&id("acme"), &id(team), &of_ops.id);
        tick(&[&alice, &bob]);
        let auth =
            sign_request_for_peer(&alice.node, &id("acme"), &bob.url(), "GET", &path).unwrap();
        let read = read_back(&bob.node, &id("acme"), &id(team), &of_ops.id, &auth);
        assert_eq!(read.unwrap_err().kind, ErrorKind::NotFound, "{what}");
    }
}

#[tokio::test]
async fn a_copy_of_a_notice_while_its_message_is_being_handed_is_told_to_come_again() {
    let (alice, app, bob, _) = two_teams().await;
    let kept = kept_on(&bob, "app", &bob.node.now_text(), 31);
    // A slow harness: the first notice waits in the runtime until the copy has been answered (the sender stopped
    // waiting and told it again), so the copy always comes while the message is being handed.
    let gate = AgentMessageGate::default();
    app.lock().unwrap().agent_message_gate = Some(gate.clone());
    let first = notice(&bob, &alice, "web", &kept.id);
    let copy = async {
        // A first notice refused before the runtime never enters: that wait is bounded too.
        tokio::time::timeout(std::time::Duration::from_secs(10), gate.entered.notified())
            .await
            .expect("the first notice reaches the runtime");
        tick(&[&alice, &bob]);
        // A copy that reached the runtime would wait at the gate for a release that only its own answer gives: the
        // wait is bounded, so that the test fails instead of hanging.
        let answer = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            notice(&bob, &alice, "web", &kept.id),
        )
        .await
        .expect("the copy is answered without being handed to the runtime");
        gate.release.notify_one();
        answer
    };
    let ((status, said), (copy_status, copy_said)) = tokio::join!(first, copy);
    assert_eq!(
        (status, said["taken"].as_bool()),
        (StatusCode::OK, Some(true)),
        "{said}"
    );
    assert_eq!(
        copy_status,
        StatusCode::SERVICE_UNAVAILABLE,
        "not a duplicate: the runtime may yet fail and the id be let go: {copy_said}"
    );
    tick(&[&alice, &bob]);
    let (status, said) = notice(&bob, &alice, "web", &kept.id).await;
    assert_eq!(
        (status, said["duplicate"].as_bool()),
        (StatusCode::OK, Some(true)),
        "{said}"
    );
    assert_eq!(app.lock().unwrap().agent_messages.len(), 1, "taken once");
}

#[tokio::test]
async fn a_copy_of_a_refused_message_is_a_duplicate_and_not_told_again() {
    let (alice, app, bob, _) = two_teams().await;
    let kept = kept_on(&bob, "app", &bob.node.now_text(), 32);
    app.lock().unwrap().takes_no_agent_ops = true;
    let (status, _) = notice(&bob, &alice, "web", &kept.id).await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "the harness takes no agent messages"
    );
    app.lock().unwrap().takes_no_agent_ops = false;
    tick(&[&alice, &bob]);
    let (status, said) = notice(&bob, &alice, "web", &kept.id).await;
    assert_eq!(
        (status, said["duplicate"].as_bool()),
        (StatusCode::OK, Some(true)),
        "{said}"
    );
    assert!(app.lock().unwrap().agent_messages.is_empty());
}

#[tokio::test]
async fn a_team_that_moved_away_takes_no_notice_of_an_agent_message() {
    let (alice, app, bob, _) = two_teams().await;
    let kept = kept_on(&bob, "app", &bob.node.now_text(), 40);
    agency_core::orgs::move_team(
        &alice.node,
        &id("acme"),
        &id("app"),
        "http://127.0.0.1:9".into(),
    )
    .unwrap();
    let (status, said) = notice(&bob, &alice, "web", &kept.id).await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .contains("http://127.0.0.1:9"),
        "{said}"
    );
    assert!(app.lock().unwrap().agent_messages.is_empty());
}
