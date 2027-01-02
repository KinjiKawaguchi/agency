//! What a copy of a decision is told when something the node checks changed after the first one was taken: the very same
//! signed document learns how its own decision ended, and no other document learns anything by it.
mod common;

use agency_adapters::memory::{AgentMessageGate, MemoryRuntimeState};
use agency_core::decisions::{accept_envelope, Accepted};
use agency_core::error::ErrorKind;
use agency_core::members::remove_member;
use agency_core::orgs::move_team;
use agency_core::outbox::deliver_due;
use agency_proto::client::DecisionState;
use agency_proto::clock::Duration;
use agency_proto::{AccountKey, Envelope, EnvelopeId, EnvelopeKind, Kind, Payload, Signed};
use common::harness_runtime::{here, of_each_other_kind, Call, Told, COME_AGAIN, NOT_KNOWN};
use common::{
    alice, answer, device, for_bob, id, joined_bob, post, sign_answer_as, Running, ENVELOPES, TOKEN,
};
use reqwest::StatusCode;
use serde_json::json;
use std::sync::{Arc, Mutex};

type Memory = Arc<Mutex<MemoryRuntimeState>>;

const ELSEWHERE: &str = "https://node-elsewhere.example";

/// What changes at the team's node after it took the first copy.
#[derive(Clone, Copy, Debug)]
enum Change {
    /// Bob is no longer a member, so neither he nor his device is known.
    BobLeft,
    TeamMoved,
    TooOld,
}

const CHANGES: [Change; 3] = [Change::BobLeft, Change::TeamMoved, Change::TooOld];

/// Bob's answer to a request of alice's team.
struct Way {
    alice: Running,
    bob: Running,
    memory: Memory,
    key: AccountKey,
    signed: Signed<Envelope>,
}

async fn way() -> Way {
    let (alice, memory) = alice().await;
    let bob = joined_bob(&alice).await;
    for_bob(&alice, &memory, "r-1");
    let key = device(&bob).await;
    agency_core::views::refresh(&bob.node).await.unwrap();
    let id = EnvelopeId::from_bytes([7; 16]);
    let signed = sign_answer_as(&bob, &key, "r-1", answer("a"), id);
    Way {
        alice,
        bob,
        memory,
        key,
        signed,
    }
}

async fn told(alice: &Running, signed: &Signed<Envelope>) -> Told {
    let accepted = accept_envelope(&alice.node, &id("acme"), &id("app"), signed.clone()).await;
    accepted.map_err(|error| (error.kind, error.code))
}

impl Way {
    async fn told(&self) -> Told {
        told(&self.alice, &self.signed).await
    }

    fn changed(&self, change: Change) {
        let (node, acme) = (&self.alice.node, id("acme"));
        self.alice.clock.advance(Duration::minutes(1));
        match change {
            Change::BobLeft => {
                node.update_config(|config| config.teams[0].people.clear())
                    .unwrap();
                drop(remove_member(node, &acme, &id("bob")).unwrap())
            }
            Change::TeamMoved => {
                drop(move_team(node, &acme, &id("app"), ELSEWHERE.into()).unwrap())
            }
            Change::TooOld => self.alice.clock.advance(Duration::days(8)),
        }
        self.alice.clock.advance(Duration::minutes(1));
    }

    /// The first copy, which the runtime is given and holds.
    async fn in_hand(&self) -> (tokio::task::JoinHandle<Told>, AgentMessageGate) {
        let gate = AgentMessageGate::default();
        self.memory.lock().unwrap().decision_gate = Some(gate.clone());
        let (node, signed) = (self.alice.node.clone(), self.signed.clone());
        let first = tokio::spawn(async move {
            let accepted = accept_envelope(&node, &id("acme"), &id("app"), signed).await;
            accepted.map_err(|error| (error.kind, error.code))
        });
        let wait =
            tokio::time::timeout(std::time::Duration::from_secs(10), gate.entered.notified());
        wait.await.expect("the runtime is asked");
        (first, gate)
    }

    /// The team's node stops while the runtime has the decision, and starts again.
    async fn cut_short(&mut self) {
        let (first, _gate) = self.in_hand().await;
        first.abort();
        assert!(first.await.is_err(), "it never ended");
        self.alice.restart().await;
        self.memory.lock().unwrap().decision_gate = None;
    }

    fn applied(&self) -> usize {
        self.memory.lock().unwrap().applied.len()
    }

    /// Other documents that carry the same id: other words, another signer, and the same words under a signature that
    /// does not fit.
    fn others(&self) -> Vec<Signed<Envelope>> {
        let envelope = self.signed.body.id.clone();
        let stranger = AccountKey::generate();
        let broken = Signed {
            signature: sign_answer_as(&self.bob, &self.key, "r-2", answer("a"), envelope.clone())
                .signature,
            ..self.signed.clone()
        };
        vec![
            sign_answer_as(&self.bob, &self.key, "r-1", answer("b"), envelope.clone()),
            sign_answer_as(&self.bob, &stranger, "r-1", answer("a"), envelope),
            broken,
        ]
    }
}

#[tokio::test]
async fn a_copy_of_what_was_applied_is_told_so_whatever_changed_since() {
    for change in CHANGES {
        let way = way().await;
        assert_eq!(way.told().await, Ok(Accepted::Applied));
        way.changed(change);
        assert_eq!(way.told().await, Ok(Accepted::Duplicate), "{change:?}");
        assert_eq!(way.applied(), 1);
    }
}

#[tokio::test]
async fn a_copy_of_what_was_cut_short_is_told_so_whatever_changed_since() {
    for change in CHANGES {
        let mut way = way().await;
        way.cut_short().await;
        way.changed(change);
        assert_eq!(way.told().await, NOT_KNOWN, "{change:?}");
        assert_eq!(way.applied(), 0);
    }
}

#[tokio::test]
async fn a_copy_of_what_is_in_hand_comes_again_whatever_changed_since() {
    for change in CHANGES {
        let way = way().await;
        let (first, gate) = way.in_hand().await;
        way.alice.clock.advance(Duration::minutes(1));
        if matches!(change, Change::TooOld) {
            way.alice.clock.advance(Duration::days(8));
        }
        let at_once = tokio::time::timeout(std::time::Duration::from_secs(10), way.told()).await;
        let told = at_once.expect("a copy does not wait for the first one");
        assert_eq!(told, COME_AGAIN, "{change:?}");
        way.memory.lock().unwrap().decision_gate = None;
        gate.release.notify_one();
        assert_eq!(first.await.unwrap(), Ok(Accepted::Applied));
        way.changed(change);
        assert_eq!(way.told().await, Ok(Accepted::Duplicate), "{change:?}");
    }
}

/// The rest is checked as if nothing had been taken: what is said of another document is what is said of one whose id the
/// node never saw.
#[tokio::test]
async fn another_document_with_the_same_id_is_told_what_a_first_one_is_told() {
    for change in CHANGES {
        let (taken, fresh) = (way().await, way().await);
        assert_eq!(taken.told().await, Ok(Accepted::Applied));
        for one in [&taken, &fresh] {
            one.changed(change);
        }
        for (other, first) in taken.others().iter().zip(fresh.others()) {
            let said = told(&taken.alice, other).await;
            assert!(said.is_err(), "{change:?}: {said:?}");
            assert_eq!(said, told(&fresh.alice, &first).await, "{change:?}");
        }
    }
}

/// An id whose decision the runtime did not take is let go: the same document is a first one again, and is checked.
#[tokio::test]
async fn a_copy_of_what_was_not_taken_is_checked_again() {
    let way = way().await;
    way.memory.lock().unwrap().refuses_decision = Some(agency_proto::runtime::RuntimeError {
        status: 503,
        message: "the harness is busy".into(),
    });
    assert_eq!(way.told().await, COME_AGAIN);
    way.changed(Change::BobLeft);
    assert_eq!(way.told().await, Err((ErrorKind::NotFound, None)));
}

/// A new ticket is handed over again after a stop. When a check refuses it by then, that says nothing of the first time.
#[tokio::test]
async fn a_ticket_that_was_cut_short_and_is_refused_now_is_not_told_as_refused() {
    let mut way = way().await;
    let key = device(&way.alice).await;
    let body = Envelope {
        kind: EnvelopeKind::CreateTicket,
        target: "app".into(),
        payload: Payload {
            text: "Rotate the key".into(),
            choice: None,
            seen: None,
        },
        account: way.alice.node.account(),
        ..way.signed.body.clone()
    };
    way.signed = Signed::sign(Kind::Envelope, body, key.public().device_id(), &key).unwrap();
    way.cut_short().await;
    way.changed(Change::TeamMoved);
    assert_eq!(way.told().await, NOT_KNOWN);
}

/// The first answer is lost on its way back, and the person's node is told how its decision ended by the next one.
#[tokio::test]
async fn the_person_whose_answer_was_lost_is_told_that_it_was_delivered() {
    for change in [Change::BobLeft, Change::TeamMoved] {
        let way = way().await;
        let request = post(&way.bob, ENVELOPES, &json!({ "envelope": way.signed }));
        let response = request.header("x-agency-token", TOKEN).send().await;
        assert_eq!(response.unwrap().status(), StatusCode::ACCEPTED);
        assert_eq!(way.told().await, Ok(Accepted::Applied));
        way.changed(change);
        deliver_due(&way.bob.node).await.unwrap();
        let log = agency_core::client::decision_log(&way.bob.node, None).unwrap();
        let state = log.entries.into_iter().next().unwrap().state;
        assert_eq!(state, DecisionState::Delivered, "{change:?}");
    }
}

/// A reply that got no answer, and that a check refuses by now: it is looked for, and the runtime is not asked again.
#[tokio::test]
async fn a_copy_of_what_got_no_answer_is_looked_for_and_not_told_as_refused() {
    for (has_landed, last) in [(true, Ok(Accepted::Applied)), (false, NOT_KNOWN)] {
        let here = here(&[Call::Late]).await;
        let reply = here.reply();
        assert_eq!(here.tried(&reply).await, COME_AGAIN);
        if has_landed {
            here.harness.land();
        }
        here.alice.clock.advance(Duration::days(8));
        here.looks_fail(true);
        assert_eq!(here.tried(&reply).await, COME_AGAIN, "nothing is known yet");
        here.looks_fail(false);
        assert_eq!(here.tried(&reply).await, last);
        let again = last.map(|_| Accepted::Duplicate);
        assert_eq!(here.tried(&reply).await, again);
        assert_eq!(here.harness.calls(), 1, "the runtime is not asked again");
    }
}

#[tokio::test]
async fn a_copy_of_any_other_kind_that_got_no_answer_is_not_told_as_refused() {
    for kind in 0..4 {
        let here = here(&[Call::Silent]).await;
        let signed = of_each_other_kind(&here).swap_remove(kind);
        assert_eq!(here.tried(&signed).await, COME_AGAIN);
        here.alice.clock.advance(Duration::days(8));
        assert_eq!(here.tried(&signed).await, NOT_KNOWN);
        assert_eq!(here.harness.calls(), 1, "the runtime is not asked again");
    }
}

/// Told as "not known", it has ended for its person: it is not handed over later, when the check passes again.
#[tokio::test]
async fn what_was_told_as_not_known_is_not_handed_over_when_the_team_is_back() {
    for is_reply in [true, false] {
        let here = here(&[Call::Late]).await;
        let mut others = of_each_other_kind(&here).into_iter();
        let signed = match is_reply {
            true => here.reply(),
            false => others
                .find(|one| one.body.kind == EnvelopeKind::Prioritize)
                .unwrap(),
        };
        let moved_to = |place: String| {
            drop(move_team(&here.alice.node, &id("acme"), &id("app"), place).unwrap());
        };
        assert_eq!(here.tried(&signed).await, COME_AGAIN);
        moved_to(ELSEWHERE.into());
        assert_eq!(here.tried(&signed).await, NOT_KNOWN);
        here.alice.clock.advance(Duration::minutes(1));
        moved_to(here.alice.url());
        assert_eq!(here.tried(&signed).await, NOT_KNOWN);
        assert_eq!(here.harness.calls(), 1, "the runtime is not asked again");
    }
}
