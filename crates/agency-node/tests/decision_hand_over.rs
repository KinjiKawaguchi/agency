//! What becomes of a decision whose sender closes the connection, or whose team's node stops, while it is applied: it is
//! never applied twice, and its person is told when nobody can know whether it took effect.
mod common;

use agency_adapters::memory::{AgentMessageGate, MemoryRuntimeState};
use agency_core::decisions::{accept_envelope, Accepted};
use agency_core::error::ErrorKind;
use agency_core::notice::{Notice, NoticeKind};
use agency_core::outbox::deliver_due;
use agency_core::push::notify_waiting;
use agency_proto::client::DecisionState;
use agency_proto::clock::Duration;
use agency_proto::runtime::RuntimeError;
use agency_proto::{AccountKey, Envelope, EnvelopeId, Signed};
use common::{
    alice, answer, body, device, for_bob, id, joined_bob, post, sign_answer_as, Running, ENVELOPES,
    TOKEN,
};
use proptest::prelude::*;
use reqwest::StatusCode;
use serde_json::json;
use std::sync::{Arc, Mutex};

type Memory = Arc<Mutex<MemoryRuntimeState>>;
type Work = tokio::task::JoinHandle<Result<Accepted, ErrorKind>>;

const CUT_SHORT: &str = "The team's node stopped while it was applying this, so it may or may not have taken effect. Check how it stands now before you decide again.";

/// Bob's answer to a request of alice's team, on its way from his node to hers, whose runtime holds what it is given.
struct Way {
    alice: Running,
    bob: Running,
    memory: Memory,
    gate: AgentMessageGate,
    key: AccountKey,
    signed: Signed<Envelope>,
}

async fn way() -> Way {
    let (alice, memory) = alice().await;
    let bob = joined_bob(&alice).await;
    for_bob(&alice, &memory, "r-1");
    let key = device(&bob).await;
    agency_core::views::refresh(&bob.node).await.unwrap();
    let gate = AgentMessageGate::default();
    memory.lock().unwrap().decision_gate = Some(gate.clone());
    let signed = sign_answer_as(
        &bob,
        &key,
        "r-1",
        answer("a"),
        EnvelopeId::from_bytes([7; 16]),
    );
    Way {
        alice,
        bob,
        memory,
        gate,
        key,
        signed,
    }
}

impl Way {
    async fn entered(&self) {
        let wait = self.gate.entered.notified();
        let wait = tokio::time::timeout(std::time::Duration::from_secs(10), wait);
        wait.await.expect("the runtime is asked");
    }

    fn applied(&self) -> usize {
        self.memory.lock().unwrap().applied.len()
    }

    fn let_through(&self) {
        self.memory.lock().unwrap().decision_gate = None;
        self.gate.release.notify_one();
    }

    /// Bob's node keeps the answer and sends it in the background.
    async fn sent_by(&self, by: &Running) {
        let request = post(by, ENVELOPES, &json!({ "envelope": self.signed }));
        let response = request.header("x-agency-token", TOKEN).send().await;
        assert_eq!(response.unwrap().status(), StatusCode::ACCEPTED);
    }

    fn tried_at_the_team_s_node(&self) -> Work {
        let (node, signed) = (self.alice.node.clone(), self.signed.clone());
        tokio::spawn(async move {
            let accepted = accept_envelope(&node, &id("acme"), &id("app"), signed).await;
            accepted.map_err(|error| error.kind)
        })
    }

    /// What a copy is told. One that reached the runtime would wait at the gate: the wait is bounded, so that the test
    /// fails instead of hanging.
    async fn copy(&self) -> Result<Accepted, ErrorKind> {
        let work = self.tried_at_the_team_s_node();
        let answer = tokio::time::timeout(std::time::Duration::from_secs(10), work).await;
        answer.expect("a copy is not applied").unwrap()
    }

    /// The process of the team's node ends while it has the decision in hand, and a new one starts.
    async fn stopped(&mut self, open: Work) {
        open.abort();
        assert!(open.await.is_err(), "it never ended");
        self.alice.restart().await;
    }

    fn later(&self, seconds: i64) {
        for node in [&self.alice, &self.bob] {
            node.clock.advance(Duration::seconds(seconds));
        }
    }
}

fn state_at(node: &Running) -> DecisionState {
    let log = agency_core::client::decision_log(&node.node, None).unwrap();
    log.entries.into_iter().next().unwrap().state
}

fn cut_short() -> DecisionState {
    DecisionState::Refused {
        message: CUT_SHORT.into(),
        code: Some("envelopeCutShort".into()),
    }
}

#[tokio::test]
async fn a_decision_whose_sender_closes_the_connection_is_applied_once() {
    let way = way().await;
    way.sent_by(&way.bob).await;
    let node = way.bob.node.clone();
    let first = tokio::spawn(async move { deliver_due(&node).await.map(|_| ()) });
    way.entered().await;
    first.abort();
    let _ = first.await;
    // The team's node notices the closed connection before the runtime answers.
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    deliver_due(&way.bob.node).await.unwrap();
    assert!(
        matches!(state_at(&way.bob), DecisionState::Queued { .. }),
        "a copy of what is in hand stays queued"
    );
    way.let_through();
    for _ in 0..200 {
        if way.applied() > 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    way.later(60);
    deliver_due(&way.bob.node).await.unwrap();
    assert_eq!(way.applied(), 1);
    assert_eq!(state_at(&way.bob), DecisionState::Delivered);
}

#[tokio::test]
async fn a_decision_whose_node_stopped_in_the_middle_is_not_applied_again_and_its_person_is_told() {
    let mut way = way().await;
    let token = json!({ "token": "ab12cd34".repeat(8), "environment": "sandbox", "label": "iPhone", "events": ["decision"] });
    let request = post(&way.bob, "/api/push/tokens", &token).header("x-agency-token", TOKEN);
    assert_eq!(request.send().await.unwrap().status(), StatusCode::OK);
    notify_waiting(&way.bob.node).await.unwrap();
    way.sent_by(&way.bob).await;
    let first = way.tried_at_the_team_s_node();
    way.entered().await;
    way.stopped(first).await;
    way.memory.lock().unwrap().decision_gate = None;

    deliver_due(&way.bob.node).await.unwrap();
    assert_eq!(way.applied(), 0, "nobody can know, so it is not tried");
    assert_eq!(state_at(&way.bob), cut_short());
    notify_waiting(&way.bob.node).await.unwrap();
    let sent = way.bob.notifier.0.lock().unwrap().sent.clone();
    assert!(
        matches!(
            sent[..],
            [(
                _,
                Notice {
                    kind: NoticeKind::Decision {
                        is_outcome_unknown: true,
                        ..
                    },
                    ..
                }
            )]
        ),
        "{sent:?}"
    );

    let again = post(&way.bob, ENVELOPES, &json!({ "envelope": way.signed }));
    let (status, said) = body(again.header("x-agency-token", TOKEN).send().await.unwrap()).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(said["code"], "envelopeCutShort");

    // Its person looks, and decides again: a decision of its own.
    let id = EnvelopeId::from_bytes([8; 16]);
    way.signed = sign_answer_as(&way.bob, &way.key, "r-1", answer("a"), id);
    assert_eq!(
        way.tried_at_the_team_s_node().await.unwrap(),
        Ok(Accepted::Applied)
    );
}

/// Alice's node with her answer for her team there, kept in the outbox.
async fn kept_here() -> (Running, Memory, Signed<Envelope>) {
    let (alice, memory) = alice().await;
    let key = device(&alice).await;
    let signed = common::sign_answer(&alice, &key, "r-1", answer("a"));
    let request = post(&alice, ENVELOPES, &json!({ "envelope": signed }));
    let response = request.header("x-agency-token", TOKEN).send().await;
    assert_eq!(response.unwrap().status(), StatusCode::ACCEPTED);
    (alice, memory, signed)
}

/// Its next try comes at once, or only when the decision is too old for one.
#[tokio::test]
async fn a_decision_for_a_team_on_this_node_that_was_cut_short_is_told_the_same() {
    for days in [0, 8] {
        let (mut alice, memory, _) = kept_here().await;
        let gate = AgentMessageGate::default();
        memory.lock().unwrap().decision_gate = Some(gate.clone());
        let node = alice.node.clone();
        let first = tokio::spawn(async move { deliver_due(&node).await.map(|_| ()) });
        gate.entered.notified().await;
        first.abort();
        let _ = first.await;
        alice.restart().await;
        memory.lock().unwrap().decision_gate = None;

        alice.clock.advance(Duration::days(days));
        deliver_due(&alice.node).await.unwrap();
        assert!(memory.lock().unwrap().applied.is_empty());
        assert_eq!(state_at(&alice), cut_short());
    }
}

/// The node stopped after the decision was applied, before the outbox let it go, and was away for more than its 7 days.
#[tokio::test]
async fn a_decision_that_was_applied_is_not_told_as_refused() {
    let (alice, memory, signed) = kept_here().await;
    accept_envelope(&alice.node, &id("acme"), &id("app"), signed)
        .await
        .unwrap();
    alice.clock.advance(Duration::days(8));
    deliver_due(&alice.node).await.unwrap();
    assert_eq!(memory.lock().unwrap().applied.len(), 1);
    let state = state_at(&alice);
    assert!(!matches!(state, DecisionState::Refused { .. }), "{state:?}");
    assert!(alice.node.store().pending_parcels().unwrap().is_empty());
}

#[tokio::test]
async fn a_mark_of_another_process_says_to_come_again_until_the_node_starts() {
    let mut way = way().await;
    let first = way.tried_at_the_team_s_node();
    way.entered().await;
    first.abort();
    let _ = first.await;
    let copy = way.copy().await;
    assert_eq!(copy, Err(ErrorKind::Unavailable));
    way.alice.restart().await;
    let copy = way.copy().await;
    assert_eq!(copy, Err(ErrorKind::Conflict));
}

#[tokio::test]
async fn a_start_leaves_alone_what_is_in_hand() {
    let mut way = way().await;
    let first = way.tried_at_the_team_s_node();
    way.entered().await;
    way.alice.restart().await;
    way.let_through();
    assert_eq!(first.await.unwrap(), Ok(Accepted::Applied));
    let copy = way.copy().await;
    assert_eq!(copy, Ok(Accepted::Duplicate));
}

#[tokio::test]
async fn an_id_an_older_release_applied_is_a_duplicate() {
    let way = way().await;
    let at = way.alice.node.now_text();
    let record = json!({ way.signed.body.id.as_str(): at }).to_string();
    std::fs::write(way.alice.data_dir().join("applied.json"), record).unwrap();
    let copy = way.copy().await;
    assert_eq!((copy, way.applied()), (Ok(Accepted::Duplicate), 0));
}

#[tokio::test]
async fn a_decision_whose_end_cannot_be_written_down_is_not_applied_again() {
    let mut way = way().await;
    let first = way.tried_at_the_team_s_node();
    way.entered().await;
    let record = way.alice.data_dir().join("applied.json");
    let kept = std::fs::read(&record).unwrap();
    std::fs::write(&record, "{ not a record").unwrap();
    way.let_through();
    assert_eq!(first.await.unwrap(), Ok(Accepted::Applied));
    let log = std::fs::read_to_string(way.alice.data_dir().join("logs/node.jsonl")).unwrap();
    assert!(log.contains("how a decision ended could not be written down"));
    way.alice.restart().await;
    let log = std::fs::read_to_string(way.alice.data_dir().join("logs/node.jsonl")).unwrap();
    assert!(log.contains("which decisions were cut short could not be found"));

    std::fs::write(&record, kept).unwrap();
    way.alice.restart().await;
    let copy = way.copy().await;
    assert_eq!((copy, way.applied()), (Err(ErrorKind::Conflict), 1));
}

/// One step of a decision's way: a try of its sender, the sender closing the connection of its last try, the end of the
/// node's process, or the answer of the runtime that holds it (`TookAndStopped`: it took it, and the node stopped before
/// it could write that down).
#[derive(Clone, Copy, Debug)]
enum Step {
    Try,
    Close,
    Stop,
    TookAndStopped,
    Takes,
    IsBusy,
}

/// What a copy must be told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Known {
    New,
    Applied,
    NobodyCan,
}

fn busy() -> Option<RuntimeError> {
    Some(RuntimeError {
        status: 503,
        message: "the harness is busy".into(),
    })
}

struct Walk {
    way: Way,
    open: Option<Work>,
    known: Known,
    effects: usize,
}

impl Walk {
    async fn step(&mut self, step: Step) {
        match (step, self.open.take()) {
            (Step::Try, None) => self.tried().await,
            (Step::Try, Some(open)) => {
                let copy = self.way.copy().await;
                assert_eq!(copy, Err(ErrorKind::Unavailable));
                self.open = Some(open);
            }
            // The route runs the work in a task of its own: a closed connection leaves it as it is.
            (Step::Close, open) => self.open = open,
            (Step::Stop, Some(open)) => {
                self.way.stopped(open).await;
                self.known = Known::NobodyCan;
            }
            (Step::TookAndStopped, Some(open)) => {
                self.way.stopped(open).await;
                self.effects += 1;
                self.known = Known::NobodyCan;
            }
            (Step::Takes, Some(open)) => {
                self.way.gate.release.notify_one();
                assert_eq!(open.await.unwrap(), Ok(Accepted::Applied));
                self.effects += 1;
                self.known = Known::Applied;
            }
            (Step::IsBusy, Some(open)) => {
                self.way.memory.lock().unwrap().refuses_decision = busy();
                self.way.gate.release.notify_one();
                assert_eq!(open.await.unwrap(), Err(ErrorKind::Unavailable));
                self.way.memory.lock().unwrap().refuses_decision = None;
            }
            (Step::Stop, None) => self.way.alice.restart().await,
            (_, None) => {}
        }
    }

    async fn tried(&mut self) {
        match self.known {
            Known::New => {
                let work = self.way.tried_at_the_team_s_node();
                self.way.entered().await;
                self.open = Some(work);
            }
            Known::Applied => assert_eq!(self.way.copy().await, Ok(Accepted::Duplicate)),
            Known::NobodyCan => assert_eq!(self.way.copy().await, Err(ErrorKind::Conflict)),
        }
    }
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let step = prop_oneof![
        5 => Just(Step::Try),
        1 => Just(Step::Close),
        1 => Just(Step::Stop),
        1 => Just(Step::TookAndStopped),
        1 => Just(Step::Takes),
        3 => Just(Step::IsBusy),
    ];
    proptest::collection::vec(step, 1..14)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Whatever the order of tries, closed connections, stops and answers, a decision takes effect at most once, and a
    /// copy is `duplicate` only once it did.
    #[test]
    fn a_decision_is_never_applied_twice(steps in steps()) {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async move {
            let mut walk = Walk { way: way().await, open: None, known: Known::New, effects: 0 };
            for step in steps {
                walk.step(step).await;
                assert!(walk.effects <= 1);
                assert!(walk.way.applied() <= 1);
            }
        });
    }
}
