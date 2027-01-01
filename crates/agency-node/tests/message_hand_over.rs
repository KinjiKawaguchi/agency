//! What becomes of a message whose hand-over to the team's runtime is cut short, or ends after the sender's node stopped
//! waiting for it: it reaches the runtime with a later try, or its writer is told that it did not.
mod common;

use agency_adapters::memory::{AgentMessageGate, MemoryRuntimeState};
use agency_core::conversations::accept_message;
use agency_core::conversations::{MessageState, RecordEntry, MESSAGES_PER_HOUR};
use agency_core::decisions::Accepted;
use agency_core::error::ErrorKind;
use agency_core::outbox::deliver_due;
use agency_core::unseen::Asker;
use agency_proto::clock::Duration;
use agency_proto::runtime::RuntimeError;
use agency_proto::{AccountKey, Message, Signed};
use common::talk::{remote, send, written};
use common::{id, Running};
use proptest::prelude::*;
use reqwest::{Client, StatusCode};
use std::sync::{Arc, Mutex};

type Memory = Arc<Mutex<MemoryRuntimeState>>;

const MESSAGES: &str = "/api/orgs/acme/teams/web/messages";

fn later(nodes: [&Running; 2], seconds: i64) {
    for node in nodes {
        node.clock.advance(Duration::seconds(seconds));
    }
}

fn gate(memory: &Memory) -> AgentMessageGate {
    let gate = AgentMessageGate::default();
    memory.lock().unwrap().message_gate = Some((id("web"), gate.clone()));
    gate
}

async fn entered(gate: &AgentMessageGate) {
    let wait = tokio::time::timeout(std::time::Duration::from_secs(10), gate.entered.notified());
    wait.await.expect("the runtime is asked");
}

async fn queued(alice: &Running, phone: &AccountKey) -> Signed<Message> {
    let signed = written(alice, phone, "web", "Where are we?");
    assert_eq!(send(alice, MESSAGES, &signed).await.0, StatusCode::ACCEPTED);
    signed
}

/// How many messages wait in the outbox of `node`.
fn waiting(node: &Running) -> usize {
    node.node.store().pending_parcels().unwrap().len()
}

fn cannot_act() -> Option<RuntimeError> {
    Some(RuntimeError {
        status: 503,
        message: "the harness is busy".into(),
    })
}

fn custody() -> Option<RuntimeError> {
    Some(RuntimeError {
        status: 400,
        message: "custody".into(),
    })
}

/// The first try of the sender's node, still open at the team's node while the runtime holds the message.
fn first_try(bob: &Running, signed: &Signed<Message>) -> tokio::task::JoinHandle<StatusCode> {
    let url = format!("{}/fed/v1/teams/acme/web/messages", bob.url());
    let request = Client::new().post(url).json(signed);
    tokio::spawn(async move { request.send().await.unwrap().status() })
}

/// How many messages the runtime took, a copy counted again.
fn taken(memory: &Memory) -> usize {
    memory.lock().unwrap().messages.len()
}

fn let_all_through(memory: &Memory, gate: &AgentMessageGate) {
    memory.lock().unwrap().message_gate = None;
    gate.release.notify_one();
}

async fn until_taken(memory: &Memory) {
    for _ in 0..200 {
        if taken(memory) > 0 {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("the runtime never took the message");
}

#[tokio::test]
async fn a_message_whose_first_try_fails_late_arrives_with_a_later_one() {
    let (alice, bob, memory, phone) = remote().await;
    let gate = gate(&memory);
    let signed = queued(&alice, &phone).await;
    let first = first_try(&bob, &signed);
    entered(&gate).await;

    // A copy is told so before the runtime is asked for anything.
    memory.lock().unwrap().views_fail = true;
    deliver_due(&alice.node).await.unwrap();
    memory.lock().unwrap().views_fail = false;
    let parcels = alice.node.store().pending_parcels().unwrap();
    let said = parcels[0].last_error.clone().unwrap();
    assert!(
        said.contains("is being handed to the team's runtime"),
        "{said}"
    );
    memory.lock().unwrap().refuses_message = cannot_act();
    let_all_through(&memory, &gate);
    assert_eq!(first.await.unwrap(), StatusCode::SERVICE_UNAVAILABLE);

    memory.lock().unwrap().refuses_message = None;
    later([&alice, &bob], 60);
    deliver_due(&alice.node).await.unwrap();
    assert_eq!((taken(&memory), waiting(&alice)), (1, 0));
}

#[tokio::test]
async fn a_message_the_runtime_takes_late_is_handed_over_once() {
    let (alice, bob, memory, phone) = remote().await;
    let gate = gate(&memory);
    let signed = queued(&alice, &phone).await;
    let first = first_try(&bob, &signed);
    entered(&gate).await;

    deliver_due(&alice.node).await.unwrap();
    assert_eq!(waiting(&alice), 1);
    let_all_through(&memory, &gate);
    assert_eq!(first.await.unwrap(), StatusCode::OK);

    later([&alice, &bob], 60);
    deliver_due(&alice.node).await.unwrap();
    assert_eq!((taken(&memory), waiting(&alice)), (1, 0));
}

#[tokio::test]
async fn a_message_whose_sender_closes_the_connection_is_still_handed_over_once() {
    let (alice, bob, memory, phone) = remote().await;
    let gate = gate(&memory);
    queued(&alice, &phone).await;
    let node = alice.node.clone();
    let first = tokio::spawn(async move { deliver_due(&node).await.map(|_| ()) });
    entered(&gate).await;
    first.abort();
    let _ = first.await;
    // The team's node notices the closed connection before the runtime answers.
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let_all_through(&memory, &gate);
    until_taken(&memory).await;

    later([&alice, &bob], 60);
    deliver_due(&alice.node).await.unwrap();
    assert_eq!((taken(&memory), waiting(&alice)), (1, 0));
}

/// Bob's node took `signed` in hand and stopped before its runtime answered.
async fn stopped_in_the_middle(bob: &Running, memory: &Memory, signed: &Signed<Message>) {
    let gate = gate(memory);
    let (node, signed) = (bob.node.clone(), signed.clone());
    let (acme, web, asker) = (id("acme"), id("web"), Asker::Federation);
    let work = tokio::spawn(async move { accept_message(&node, &acme, &web, signed, asker).await });
    entered(&gate).await;
    work.abort();
    assert!(work.await.is_err(), "it never ended");
    memory.lock().unwrap().message_gate = None;
}

fn state_at(node: &Running, signed: &Signed<Message>) -> Option<MessageState> {
    let kept = node.node.store().conversation(&id("acme"), &id("web"));
    kept.unwrap()
        .into_iter()
        .find_map(|record| match record.entry {
            RecordEntry::Message { id, state, .. } if id == signed.body.id => Some(state),
            _ => None,
        })
}

#[tokio::test]
async fn a_message_whose_node_stopped_in_the_middle_is_handed_over_again() {
    let (alice, bob, memory, phone) = remote().await;
    let signed = queued(&alice, &phone).await;
    stopped_in_the_middle(&bob, &memory, &signed).await;
    assert_eq!(taken(&memory), 0);
    let later = written(&alice, &phone, "web", "And one more.");
    assert_eq!(first_try(&bob, &later).await.unwrap(), StatusCode::OK);
    let entries = || {
        let store = bob.node.store();
        store.conversation(&id("acme"), &id("web")).unwrap()
    };
    let before = entries();
    assert!(before[0].is_message(&signed.body.id));

    deliver_due(&alice.node).await.unwrap();
    assert_eq!((taken(&memory), waiting(&alice)), (2, 0));
    assert_eq!(
        entries(),
        before,
        "the message keeps its one entry, in its place"
    );

    let copy = first_try(&bob, &signed).await.unwrap();
    assert_eq!((copy, taken(&memory)), (StatusCode::OK, 2));
}

#[tokio::test]
async fn a_message_cut_short_ends_with_its_hour_and_its_writer_is_told() {
    let (alice, bob, memory, phone) = remote().await;
    let signed = queued(&alice, &phone).await;
    stopped_in_the_middle(&bob, &memory, &signed).await;

    later([&alice, &bob], 61 * 60);
    deliver_due(&alice.node).await.unwrap();
    assert_eq!((taken(&memory), waiting(&alice)), (0, 0));
    assert_eq!(state_at(&alice, &signed), Some(MessageState::Expired));
    let late = first_try(&bob, &signed).await.unwrap();
    assert_eq!((late, taken(&memory)), (StatusCode::BAD_REQUEST, 0));
}

#[tokio::test]
async fn a_message_cut_short_does_not_count_against_itself_in_the_rate() {
    let (alice, bob, memory, phone) = remote().await;
    for _ in 1..MESSAGES_PER_HOUR {
        let other = written(&alice, &phone, "web", "Another one.");
        assert_eq!(first_try(&bob, &other).await.unwrap(), StatusCode::OK);
    }
    let last = written(&alice, &phone, "web", "The last of the hour.");
    stopped_in_the_middle(&bob, &memory, &last).await;
    assert_eq!(first_try(&bob, &last).await.unwrap(), StatusCode::OK);
    assert_eq!(taken(&memory), MESSAGES_PER_HOUR);
    let more = written(&alice, &phone, "web", "One too many.");
    let refused = first_try(&bob, &more).await.unwrap();
    assert_eq!(refused, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn an_id_an_older_release_took_is_a_duplicate() {
    let (alice, bob, memory, phone) = remote().await;
    let signed = written(&alice, &phone, "web", "Where are we?");
    let store = bob.node.store();
    store
        .record_message_taken(&signed.body.id, &bob.node.now_text())
        .unwrap();
    let copy = first_try(&bob, &signed).await.unwrap();
    assert_eq!((copy, taken(&memory)), (StatusCode::OK, 0));
}

#[tokio::test]
async fn a_message_refused_for_good_late_is_not_handed_over_again() {
    let (alice, bob, memory, phone) = remote().await;
    let signed = written(&alice, &phone, "web", "Where are we?");
    memory.lock().unwrap().refuses_message = custody();
    let first = first_try(&bob, &signed).await.unwrap();
    assert_eq!(first, StatusCode::BAD_REQUEST);
    assert_eq!(state_at(&bob, &signed), Some(MessageState::Refused));
    memory.lock().unwrap().refuses_message = None;
    let copy = first_try(&bob, &signed).await.unwrap();
    assert_eq!((copy, taken(&memory)), (StatusCode::OK, 0));
}

#[tokio::test]
async fn a_message_taken_while_its_record_cannot_be_written_is_taken_all_the_same() {
    let (alice, bob, memory, phone) = remote().await;
    let gate = gate(&memory);
    let signed = written(&alice, &phone, "web", "Where are we?");
    let first = first_try(&bob, &signed);
    entered(&gate).await;
    let record = bob.data_dir().join("messages-taken.json");
    let kept = std::fs::read(&record).unwrap();
    std::fs::write(&record, "{ not a record").unwrap();
    let_all_through(&memory, &gate);
    assert_eq!(first.await.unwrap(), StatusCode::OK);
    let log = std::fs::read_to_string(bob.data_dir().join("logs/node.jsonl")).unwrap();
    assert!(log.contains("that the runtime of acme/web took a message could not be written down"));

    std::fs::write(&record, kept).unwrap();
    let copy = first_try(&bob, &signed).await.unwrap();
    assert_eq!(copy, StatusCode::OK);
    assert_eq!(
        taken(&memory),
        2,
        "the runtime is asked again, and stores one id once"
    );
}

/// One step of a message's way: a try of its sender, the end of the node's process while it has the message in hand, or
/// the answer of the runtime that holds it.
#[derive(Clone, Copy, Debug)]
enum Step {
    Try,
    Stop,
    Takes,
    IsBusy,
    Refuses,
}

/// A message's way at the team's node, step by step, with what each step must leave.
struct Way {
    bob: Running,
    memory: Memory,
    gate: AgentMessageGate,
    signed: Signed<Message>,
    open: Option<tokio::task::JoinHandle<Result<Accepted, ErrorKind>>>,
    is_settled: bool,
}

impl Way {
    /// What a copy is told. One that reached the runtime would wait at the gate: the wait is bounded, so that the test
    /// fails instead of hanging.
    async fn copy(&self) -> Result<Accepted, ErrorKind> {
        let answer = tokio::time::timeout(std::time::Duration::from_secs(10), self.sent()).await;
        answer.expect("a copy is not handed over").unwrap()
    }

    fn sent(&self) -> tokio::task::JoinHandle<Result<Accepted, ErrorKind>> {
        let (node, signed) = (self.bob.node.clone(), self.signed.clone());
        let (acme, web, asker) = (id("acme"), id("web"), Asker::Federation);
        tokio::spawn(async move {
            let accepted = accept_message(&node, &acme, &web, signed, asker).await;
            accepted.map_err(|error| error.kind)
        })
    }

    async fn step(&mut self, step: Step) {
        match (step, self.open.take()) {
            (Step::Try, None) if self.is_settled => {
                assert_eq!(self.copy().await, Ok(Accepted::Duplicate));
            }
            (Step::Try, None) => {
                self.open = Some(self.sent());
                entered(&self.gate).await;
            }
            (Step::Try, Some(open)) => {
                assert_eq!(self.copy().await, Err(ErrorKind::Unavailable));
                self.open = Some(open);
            }
            (Step::Stop, Some(open)) => {
                open.abort();
                assert!(open.await.is_err());
            }
            (answer, Some(open)) => self.answered(answer, open).await,
            (_, None) => {}
        }
    }

    async fn answered(
        &mut self,
        answer: Step,
        open: tokio::task::JoinHandle<Result<Accepted, ErrorKind>>,
    ) {
        let (refusal, said) = match answer {
            Step::IsBusy => (cannot_act(), Err(ErrorKind::Unavailable)),
            Step::Refuses => (custody(), Err(ErrorKind::BadRequest)),
            _ => (None, Ok(Accepted::Applied)),
        };
        self.memory.lock().unwrap().refuses_message = refusal;
        self.gate.release.notify_one();
        assert_eq!(open.await.unwrap(), said);
        self.is_settled = !matches!(answer, Step::IsBusy);
    }
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let step = prop_oneof![
        4 => Just(Step::Try),
        2 => Just(Step::Stop),
        1 => Just(Step::Takes),
        2 => Just(Step::IsBusy),
        1 => Just(Step::Refuses),
    ];
    proptest::collection::vec(step, 1..14)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Whatever the order of tries, stops and answers, `duplicate` is said only of a message its runtime took or refused
    /// for good, a copy of one in hand is told to come again, and the runtime takes the message at most once.
    #[test]
    fn a_copy_is_a_duplicate_only_once_the_message_is_settled(steps in steps()) {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async move {
            let (alice, bob, memory, phone) = remote().await;
            let gate = gate(&memory);
            let signed = written(&alice, &phone, "web", "Where are we?");
            let mut way = Way { bob, memory, gate, signed, open: None, is_settled: false };
            for step in steps {
                way.step(step).await;
            }
            assert!(taken(&way.memory) <= 1);
        });
    }
}
