//! An answer that says what it is (`intent`: a comment or a question): a team on this node's runtime is handed it
//! whole, and a team on another node is sent it only when that node can take it. One that was read recently
//! and lacks the capability `answerIntent` is refused at once, naming its release, instead of queueing an
//! envelope it would refuse; a node not read, or not read lately, says nothing.
mod common;

use agency_core::decisions::DecisionNote;
use agency_core::kept::{keep_signed, Kept};
use agency_core::orgs;
use agency_core::peer_about::PeerAbout;
use agency_core::ErrorKind;
use agency_proto::about::{About, Capability};
use agency_proto::clock::{self, Duration};
use agency_proto::org::TeamPlace;
use agency_proto::{AnswerIntent, Envelope, EnvelopeId, EnvelopeKind, Kind, Payload, Signed};
use common::{alice, decide_as, device, id, Running};
use std::collections::BTreeMap;

const EXT: &str = "http://ext.example";

fn payload(intent: Option<AnswerIntent>) -> Payload {
    Payload {
        text: "Why 25%?".into(),
        choice: None,
        intent,
    }
}

fn with_ext(running: Running, kept: Option<(About, Duration)>) -> Running {
    orgs::add_team(
        &running.node,
        &id("acme"),
        TeamPlace::new(id("ext"), "ext", EXT.to_owned()),
    )
    .unwrap();
    if let Some((about, age)) = kept {
        let at = clock::format(running.node.now() - age);
        let entry = PeerAbout {
            about: Some(about),
            read_at: Some(at.clone()),
            tried_at: at,
            ..PeerAbout::default()
        };
        let abouts = BTreeMap::from([(EXT.to_owned(), entry)]);
        running
            .node
            .store()
            .save_peer_abouts(&id("acme"), &abouts)
            .unwrap();
    }
    running
}

fn without_intent(release: &str) -> About {
    let mut about = About::of_release(release);
    about
        .capabilities
        .retain(|name| name != Capability::AnswerIntent.name());
    about
}

fn keep(
    running: &Running,
    key: &agency_proto::AccountKey,
    payload: Payload,
    byte: u8,
) -> agency_core::Result<Kept> {
    let body = Envelope {
        id: EnvelopeId::from_bytes([byte; 16]),
        kind: EnvelopeKind::Answer,
        org: id("acme"),
        team: id("ext"),
        target: "r-1".into(),
        payload,
        account: running.node.account(),
        at: running.node.now_text(),
    };
    let signed = Signed::sign(Kind::Envelope, body, key.public().device_id(), key).unwrap();
    keep_signed(
        &running.node,
        &running.node.account(),
        &id("acme"),
        &id("ext"),
        signed,
        DecisionNote::default(),
    )
}

#[tokio::test]
async fn a_team_on_this_node_is_handed_the_intent_of_a_comment() {
    let (alice, memory) = alice().await;
    let key = device(&alice).await;
    decide_as(&alice, &key, "r-1", payload(Some(AnswerIntent::Question)))
        .await
        .unwrap();
    let applied = memory.lock().unwrap().applied.clone();
    assert_eq!(applied.len(), 1);
    assert_eq!(applied[0].payload.intent, Some(AnswerIntent::Question));
    assert_eq!(applied[0].payload.choice, None);
}

#[tokio::test]
async fn an_intent_with_a_choice_or_without_words_is_not_an_answer() {
    let (alice, memory) = alice().await;
    let key = device(&alice).await;
    for (what, payload) in [
        (
            "a choice",
            Payload {
                text: "words".into(),
                choice: Some("a".into()),
                intent: Some(AnswerIntent::Comment),
            },
        ),
        (
            "no words",
            Payload {
                text: " ".into(),
                choice: None,
                intent: Some(AnswerIntent::Comment),
            },
        ),
    ] {
        let refused = decide_as(&alice, &key, "r-1", payload).await.unwrap_err();
        assert_eq!(refused.kind, ErrorKind::BadRequest, "{what}");
    }
    assert!(memory.lock().unwrap().applied.is_empty());
}

#[tokio::test]
async fn a_node_read_lately_without_the_capability_is_not_sent_an_intent() {
    let (alice, _) = alice().await;
    let kept = Some((without_intent("0.7.0"), Duration::hours(1)));
    let alice = with_ext(alice, kept);
    let key = device(&alice).await;

    let refused = keep(&alice, &key, payload(Some(AnswerIntent::Comment)), 1).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::BadRequest);
    assert!(
        refused.message.contains("release 0.7.0"),
        "{}",
        refused.message
    );
    assert!(refused.message.contains("needs an update"));
    assert!(alice.node.store().recent_decisions(10).is_empty());
    let plain = keep(&alice, &key, payload(None), 2).unwrap();
    assert!(
        matches!(plain, Kept::Queued(_)),
        "the same comment without an intent is kept as ever"
    );
}

#[tokio::test]
async fn a_node_that_lists_it_or_was_not_read_lately_is_sent_the_intent() {
    for (what, kept) in [
        (
            "lists it",
            Some((About::of_release("0.8.0"), Duration::hours(1))),
        ),
        ("never read", None),
        (
            "read four days ago",
            Some((without_intent("0.7.0"), Duration::days(4))),
        ),
    ] {
        let (alice, _) = alice().await;
        let alice = with_ext(alice, kept);
        let key = device(&alice).await;
        let kept = keep(&alice, &key, payload(Some(AnswerIntent::Question)), 3).unwrap();
        assert!(matches!(kept, Kept::Queued(_)), "{what}");
    }
}
