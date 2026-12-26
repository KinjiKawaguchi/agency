//! A priority decision, or a new ticket, for a team on another node is kept by the home node only when that node can
//! take it: one that was read recently and lacks the capability `prioritize` (or `createTicket`) is refused at once,
//! naming its release, instead of queueing a decision it would refuse. A node not read, or not read lately, says nothing.
mod common;

use agency_core::decisions::DecisionNote;
use agency_core::kept::{keep_signed, Kept};
use agency_core::orgs;
use agency_core::peer_about::PeerAbout;
use agency_core::ErrorKind;
use agency_proto::about::{About, Capability};
use agency_proto::clock::{self, Duration};
use agency_proto::org::TeamPlace;
use agency_proto::ticket_change::Seen;
use agency_proto::view::WorkStatus;
use agency_proto::{Envelope, EnvelopeId, EnvelopeKind, Kind, Payload, Signed};
use common::{alice, device, id, Running};
use std::collections::BTreeMap;

/// alice's node with a team `ext` on another node at `url`, which has `kept` as alice's last read of it.
fn alice_with_ext(running: Running, url: &str, kept: Option<(About, Duration)>) -> Running {
    orgs::add_team(
        &running.node,
        &id("acme"),
        TeamPlace::new(id("ext"), "ext", url.to_owned()),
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
        let abouts = BTreeMap::from([(url.to_owned(), entry)]);
        running
            .node
            .store()
            .save_peer_abouts(&id("acme"), &abouts)
            .unwrap();
    }
    running
}

fn about_without(release: &str, lacking: Capability) -> About {
    let mut about = About::of_release(release);
    about.capabilities.retain(|name| name != lacking.name());
    about
}

fn decision(
    running: &Running,
    key: &agency_proto::AccountKey,
    kind: EnvelopeKind,
    byte: u8,
) -> Signed<Envelope> {
    let (target, text, choice) = match kind {
        EnvelopeKind::Prioritize => ("app#12", "", Some("high")),
        EnvelopeKind::CreateTicket => ("app#10", "A new ticket", None),
        EnvelopeKind::SetStatus => ("app#12", "", Some("done")),
        EnvelopeKind::Assign => ("app#12", "", Some("dev")),
        _ => ("r-1", "", Some("a")),
    };
    let body = Envelope {
        id: EnvelopeId::from_bytes([byte; 16]),
        kind,
        org: id("acme"),
        team: id("ext"),
        target: target.into(),
        payload: Payload {
            text: text.into(),
            choice: choice.map(str::to_owned),
            seen: kind.changes_task().then_some(Seen {
                status: WorkStatus::Next,
                assignee: None,
            }),
        },
        account: running.node.account(),
        at: running.node.now_text(),
    };
    Signed::sign(Kind::Envelope, body, key.public().device_id(), key).unwrap()
}

async fn keep(
    running: &Running,
    key: &agency_proto::AccountKey,
    kind: EnvelopeKind,
    byte: u8,
) -> agency_core::Result<Kept> {
    let signed = decision(running, key, kind, byte);
    keep_signed(
        &running.node,
        &running.node.account(),
        &id("acme"),
        &id("ext"),
        signed,
        DecisionNote::default(),
    )
}

const EXT: &str = "http://ext.example";

#[tokio::test]
async fn a_node_read_lately_without_the_capability_is_not_sent_a_priority() {
    let (alice, _) = alice().await;
    let kept = Some((
        about_without("0.2.0", Capability::Prioritize),
        Duration::hours(1),
    ));
    let alice = alice_with_ext(alice, EXT, kept);
    let key = device(&alice).await;

    let refused = keep(&alice, &key, EnvelopeKind::Prioritize, 1)
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::BadRequest);
    assert!(
        refused.message.contains("release 0.2.0"),
        "{}",
        refused.message
    );
    assert!(refused.message.contains("needs an update"));
    assert!(
        alice.node.store().recent_decisions(10).unwrap().is_empty(),
        "nothing is logged or queued for it"
    );
    let answer = keep(&alice, &key, EnvelopeKind::Answer, 2).await.unwrap();
    assert!(
        matches!(answer, Kept::Queued(_)),
        "an answer to the same node is kept as ever"
    );
}

#[tokio::test]
async fn a_node_that_lists_it_or_was_not_read_lately_is_sent_the_priority() {
    for (what, kept) in [
        (
            "lists it",
            Some((About::of_release("0.5.0"), Duration::hours(1))),
        ),
        ("never read", None),
        (
            "read four days ago",
            Some((
                about_without("0.2.0", Capability::Prioritize),
                Duration::days(4),
            )),
        ),
    ] {
        let (alice, _) = alice().await;
        let alice = alice_with_ext(alice, EXT, kept);
        let key = device(&alice).await;
        let kept = keep(&alice, &key, EnvelopeKind::Prioritize, 3)
            .await
            .unwrap();
        assert!(matches!(kept, Kept::Queued(_)), "{what}");
    }
}

#[tokio::test]
async fn a_node_read_lately_without_createticket_is_not_sent_a_new_ticket() {
    let (alice, _) = alice().await;
    let kept = Some((
        about_without("0.2.0", Capability::CreateTicket),
        Duration::hours(1),
    ));
    let alice = alice_with_ext(alice, EXT, kept);
    let key = device(&alice).await;

    let refused = keep(&alice, &key, EnvelopeKind::CreateTicket, 4)
        .await
        .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::BadRequest);
    assert!(
        refused.message.contains("release 0.2.0"),
        "{}",
        refused.message
    );
    assert!(refused.message.contains("a ticket being created"));
    assert!(alice.node.store().recent_decisions(10).unwrap().is_empty());
    let priority = keep(&alice, &key, EnvelopeKind::Prioritize, 5)
        .await
        .unwrap();
    assert!(
        matches!(priority, Kept::Queued(_)),
        "a node without createTicket still takes a priority it lists"
    );
}

#[tokio::test]
async fn a_node_that_lists_createticket_or_was_not_read_lately_is_sent_the_new_ticket() {
    for (what, kept) in [
        (
            "lists it",
            Some((About::of_release("0.5.0"), Duration::hours(1))),
        ),
        ("never read", None),
        (
            "read four days ago",
            Some((
                about_without("0.2.0", Capability::CreateTicket),
                Duration::days(4),
            )),
        ),
    ] {
        let (alice, _) = alice().await;
        let alice = alice_with_ext(alice, EXT, kept);
        let key = device(&alice).await;
        let kept = keep(&alice, &key, EnvelopeKind::CreateTicket, 6)
            .await
            .unwrap();
        assert!(matches!(kept, Kept::Queued(_)), "{what}");
    }
}

#[tokio::test]
async fn a_node_read_lately_without_setstatus_or_assign_is_not_sent_that_change() {
    for (capability, kind, other, words) in [
        (
            Capability::SetStatus,
            EnvelopeKind::SetStatus,
            EnvelopeKind::Assign,
            "a task's status being set",
        ),
        (
            Capability::Assign,
            EnvelopeKind::Assign,
            EnvelopeKind::SetStatus,
            "a task being given to someone",
        ),
    ] {
        let (alice, _) = alice().await;
        let kept = Some((about_without("0.2.0", capability), Duration::hours(1)));
        let alice = alice_with_ext(alice, EXT, kept);
        let key = device(&alice).await;

        let refused = keep(&alice, &key, kind, 6).await.unwrap_err();
        assert_eq!(refused.kind, ErrorKind::BadRequest);
        assert!(refused.message.contains(words), "{}", refused.message);
        let sent = keep(&alice, &key, other, 7).await.unwrap();
        assert!(
            matches!(sent, Kept::Queued(_)),
            "the other change is still sent"
        );
    }
}
