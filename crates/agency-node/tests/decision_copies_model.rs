//! The life of a decision's id on the node that runs the team (agency#2985): the id is recorded before the team's runtime is
//! handed the decision, so that a stop, or a write that fails, after the runtime took it cannot let a copy be taken again;
//! and the id is let go when the runtime did not take the decision, so that a copy is taken as a first one.
//!
//! The property, for any order of copies of one decision, each meeting any outcome of the runtime, a record that cannot be
//! written, or a stop of the node in the middle of the effect:
//! - the runtime takes the decision at most once, and a copy that comes after it did is a duplicate the runtime is not asked;
//! - after a stop in the middle nobody can know whether the runtime took it: each copy is refused with the code that says
//!   so, and the runtime is not asked;
//! - a copy that finds the id let go reaches the runtime again, so that a decision the runtime did not take is never lost;
//! - a record that cannot be written refuses the copy before the runtime is handed anything;
//! - the file of applied ids holds the id exactly while the model says it is recorded;
//! - after a call that got no answer in time nobody can know whether the runtime took it, and the node remembers that: a
//!   decision the team's view shows is applied, and one that it does not show is handed over again; from then on it is never
//!   told as refused, but with the code that says that nobody can know.
//!
//! Assumed: a request the runtime took no longer waits for its addressee by the time a copy arrives.
mod common;

use agency_adapters::memory::MemoryRuntimeState;
use agency_core::config::HostedTeam;
use agency_core::decisions::Accepted;
use agency_core::ports::{PartialRuntime, TeamRuntime};
use agency_core::ErrorKind;
use agency_proto::refusal::RefusalCode;
use agency_proto::runtime::RuntimeError;
use agency_proto::view::ThreadMessage;
use agency_proto::{AccountKey, Envelope, EnvelopeId, Kind, Payload, Signed};
use agency_proto::{RuntimeDecision, Timestamp};
use async_trait::async_trait;
use common::{alice_on, id, memory_runtime, node, Running};
use proptest::prelude::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// What the runtime does with the next decision it is handed.
#[derive(Clone, Copy, Debug)]
enum Outcome {
    Takes,
    /// Takes the decision and gives no answer in time; its view shows what it took.
    LandsLate,
    /// The same, and its view no longer has the request.
    LandsUnseen,
    /// Gives no answer in time, and took nothing.
    Stalls,
    Refuses(u16),
    IsDown,
    /// Never answers: the node is stopped before it does.
    Hangs,
}

fn stalled() -> RuntimeError {
    RuntimeError {
        status: 503,
        message: "the team runtime did not answer within 20 seconds".into(),
    }
}

struct Scripted {
    inner: Arc<dyn TeamRuntime>,
    decides: AtomicUsize,
    /// How many times the runtime took the decision.
    takes: AtomicUsize,
    /// Whether it took it: the request no longer waits for its addressee.
    has_taken: AtomicBool,
    /// The decision as its view shows it in the request's thread, unless it took it unseen.
    shown: Mutex<Option<RuntimeDecision>>,
    next: Mutex<Outcome>,
}

#[async_trait]
impl PartialRuntime for Scripted {
    async fn view(&self, team: &HostedTeam) -> Result<agency_proto::TeamView, RuntimeError> {
        let mut view = self.inner.view(team).await?;
        if self.has_taken.load(Ordering::SeqCst) {
            view.requests.retain(|request| request.id != "r-1");
        }
        Ok(view)
    }

    async fn view_with_team_turn(
        &self,
        team: &HostedTeam,
    ) -> Result<agency_proto::TeamView, RuntimeError> {
        let mut view = self.inner.view(team).await?;
        let shown = self.shown.lock().unwrap().clone();
        if self.has_taken.load(Ordering::SeqCst) {
            view.requests
                .retain(|request| request.id != "r-1" || shown.is_some());
        }
        for request in view.requests.iter_mut().filter(|one| one.id == "r-1") {
            request.thread = shown.as_ref().map(|decision| {
                vec![ThreadMessage {
                    from: "owner".into(),
                    text: decision.payload.text.clone(),
                    choice: decision.payload.choice.clone(),
                    by: Some(decision.by.clone()),
                    at: Timestamp::parse("2099-01-01T00:00:00Z").unwrap(),
                }]
            });
        }
        Ok(view)
    }

    async fn talk_setup(
        &self,
        team: &HostedTeam,
    ) -> Result<agency_core::talk_check::TalkSetup, RuntimeError> {
        self.inner.talk_setup(team).await
    }

    async fn decide(
        &self,
        team: &HostedTeam,
        decision: RuntimeDecision,
    ) -> Result<(), RuntimeError> {
        self.decides.fetch_add(1, Ordering::SeqCst);
        let outcome = *self.next.lock().unwrap();
        match outcome {
            Outcome::Takes | Outcome::LandsLate | Outcome::LandsUnseen => {
                self.takes.fetch_add(1, Ordering::SeqCst);
                self.has_taken.store(true, Ordering::SeqCst);
                if matches!(outcome, Outcome::LandsLate) {
                    *self.shown.lock().unwrap() = Some(decision.clone());
                }
                if !matches!(outcome, Outcome::Takes) {
                    return Err(stalled());
                }
                self.inner.decide(team, decision).await
            }
            Outcome::Stalls => Err(stalled()),
            Outcome::Refuses(status) => Err(RuntimeError {
                status,
                message: "no".into(),
            }),
            Outcome::IsDown => Err(RuntimeError {
                status: 503,
                message: "down".into(),
            }),
            Outcome::Hangs => std::future::pending().await,
        }
    }

    async fn token_usage(
        &self,
        team: &HostedTeam,
        days: u32,
    ) -> Result<agency_proto::TokenUsage, RuntimeError> {
        self.inner.token_usage(team, days).await
    }

    async fn activity(
        &self,
        team: &HostedTeam,
        since: &agency_proto::Timestamp,
        limit: u32,
    ) -> Result<agency_proto::activity::Activity, RuntimeError> {
        self.inner.activity(team, since, limit).await
    }
}

/// One copy of the decision arrives.
#[derive(Clone, Copy, Debug)]
struct Copy {
    outcome: Outcome,
    /// The file of applied ids cannot be written while this copy is taken.
    is_record_blocked: bool,
}

fn copies() -> impl Strategy<Value = Vec<Copy>> {
    let outcome = prop_oneof![
        Just(Outcome::Takes),
        Just(Outcome::LandsLate),
        Just(Outcome::LandsUnseen),
        Just(Outcome::Stalls),
        Just(Outcome::Refuses(400)),
        Just(Outcome::Refuses(404)),
        Just(Outcome::IsDown),
        Just(Outcome::Hangs),
    ];
    let copy =
        (outcome, proptest::bool::weighted(0.25)).prop_map(|(outcome, is_record_blocked)| Copy {
            outcome,
            is_record_blocked,
        });
    proptest::collection::vec(copy, 1..7)
}

async fn node_with(
    runtime_state: &Arc<Mutex<MemoryRuntimeState>>,
    runtime: Arc<Scripted>,
) -> (Running, AccountKey) {
    let alice = alice_on(node("alice", runtime).await, runtime_state);
    let key = common::hardware_device(&alice).await;
    (alice, key)
}

fn signed_answer(alice: &Running, key: &AccountKey) -> Signed<Envelope> {
    let envelope = Envelope {
        id: EnvelopeId::from_bytes([0x77; 16]),
        kind: agency_proto::EnvelopeKind::Answer,
        org: id("acme"),
        team: id("app"),
        target: "r-1".into(),
        payload: Payload {
            text: "go".into(),
            choice: None,
            seen: None,
        },
        account: alice.node.account(),
        at: alice.node.now_text(),
    };
    Signed::sign(Kind::Envelope, envelope, key.public().device_id(), key).unwrap()
}

/// What the node holds of applied ids, which names the envelope's id while it is recorded.
fn is_recorded(alice: &Running, signed: &Signed<Envelope>) -> bool {
    let held = std::fs::read_to_string(alice.data_dir().join("applied.json")).unwrap_or_default();
    held.contains(
        &serde_json::to_value(signed.body.id.clone())
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned(),
    )
}

/// The model of the id: how far the node knows the decision came, how many times the runtime took it, and how often it was
/// asked.
#[derive(Default)]
struct Model {
    known: Known,
    taken: usize,
    asked: usize,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Known {
    #[default]
    Nothing,
    Unanswered,
    CutShort,
    Applied,
}

async fn run(steps: Vec<Copy>) -> Result<(), TestCaseError> {
    let (inner, memory) = memory_runtime();
    let runtime = Arc::new(Scripted {
        inner,
        decides: AtomicUsize::new(0),
        takes: AtomicUsize::new(0),
        has_taken: AtomicBool::new(false),
        shown: Mutex::new(None),
        next: Mutex::new(Outcome::Takes),
    });
    let (mut alice, key) = node_with(&memory, runtime.clone()).await;
    let signed = signed_answer(&alice, &key);
    let blocked = agency_adapters::files::temp_path(&alice.data_dir().join("applied.json"));
    let mut model = Model::default();
    for (index, step) in steps.iter().enumerate() {
        *runtime.next.lock().unwrap() = step.outcome;
        if step.is_record_blocked {
            std::fs::create_dir(&blocked).unwrap();
        }
        let (acme, app) = (id("acme"), id("app"));
        let taking =
            agency_core::decisions::accept_envelope(&alice.node, &acme, &app, signed.clone());
        let answer = tokio::time::timeout(std::time::Duration::from_millis(150), taking).await;
        if step.is_record_blocked {
            std::fs::remove_dir(&blocked).unwrap();
        }
        if answer.is_err() {
            alice.restart().await;
        }
        let at = format!("step {index} {step:?}");
        check_step(&mut model, step, &answer, &at)?;
        prop_assert_eq!(
            runtime.decides.load(Ordering::SeqCst),
            model.asked,
            "{}: asked",
            at
        );
        prop_assert_eq!(
            runtime.takes.load(Ordering::SeqCst),
            model.taken,
            "{}: taken",
            at
        );
        prop_assert!(
            model.taken <= 1,
            "{}: the runtime took it more than once",
            at
        );
        prop_assert_eq!(
            is_recorded(&alice, &signed),
            model.known != Known::Nothing,
            "{}: recorded",
            at
        );
    }
    Ok(())
}

type Answer = Result<agency_core::Result<Accepted>, tokio::time::error::Elapsed>;

/// What a step is told, and what the model holds after it.
fn check_step(
    model: &mut Model,
    step: &Copy,
    answer: &Answer,
    at: &str,
) -> Result<(), TestCaseError> {
    let refused = |kind: ErrorKind, code: Option<RefusalCode>| matches!(answer, Ok(Err(error)) if error.kind == kind && error.code == code);
    let is_unavailable = refused(ErrorKind::Unavailable, None);
    let is_not_known = refused(ErrorKind::Conflict, Some(RefusalCode::EnvelopeCutShort));
    let is_applied = matches!(answer, Ok(Ok(Accepted::Applied)));
    let (is_told, known) = match (model.known, step.outcome) {
        (Known::CutShort, _) => (is_not_known, Known::CutShort),
        (Known::Applied, _) => (
            matches!(answer, Ok(Ok(Accepted::Duplicate))),
            Known::Applied,
        ),
        // The request waits no more and the view does not say why: nobody can know.
        (Known::Unanswered, _) if model.taken > 0 => (is_not_known, Known::CutShort),
        (known, _) if step.is_record_blocked => (is_unavailable, known),
        (known, outcome) => {
            model.asked += 1;
            let has_taken = matches!(
                outcome,
                Outcome::Takes | Outcome::LandsLate | Outcome::LandsUnseen
            );
            model.taken += usize::from(has_taken);
            match outcome {
                Outcome::Takes | Outcome::LandsLate => (is_applied, Known::Applied),
                Outcome::LandsUnseen | Outcome::Stalls => (is_unavailable, Known::Unanswered),
                Outcome::Refuses(_) if known == Known::Unanswered => {
                    (is_not_known, Known::CutShort)
                }
                Outcome::Refuses(400) => (refused(ErrorKind::BadRequest, None), known),
                Outcome::Refuses(_) => (refused(ErrorKind::NotFound, None), known),
                Outcome::IsDown => (is_unavailable, known),
                Outcome::Hangs => (answer.is_err(), Known::CutShort),
            }
        }
    };
    prop_assert!(is_told, "{}: {:?}", at, answer);
    model.known = known;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_runtime_takes_a_decision_at_most_once_and_one_it_did_not_take_is_never_lost() {
    let mut runner = proptest::test_runner::TestRunner::new(ProptestConfig {
        cases: 24,
        failure_persistence: None,
        ..ProptestConfig::default()
    });
    let handle = tokio::runtime::Handle::current();
    let result = runner.run(&copies(), |steps| {
        tokio::task::block_in_place(|| handle.block_on(run(steps)))
    });
    if let Err(failure) = result {
        panic!("{failure}");
    }
}
