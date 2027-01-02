//! A decision whose call to the team's runtime got no answer: the runtime may have carried it out all the same. The node
//! looks for it in the team's view, hands it over again when it is not there, and never tells it as refused from then on.
mod common;

use agency_adapters::memory::ManualClock;
use agency_core::config::HostedTeam;
use agency_core::decisions::{accept_envelope, Accepted};
use agency_core::outbox::deliver_due;
use agency_core::ports::{PartialRuntime, TeamRuntime};
use agency_core::{pending_root, ErrorKind};
use agency_proto::client::DecisionState;
use agency_proto::clock::Duration;
use agency_proto::prioritize::PriorityChoice;
use agency_proto::refusal::RefusalCode;
use agency_proto::runtime::RuntimeError;
use agency_proto::ticket_change::{Seen, TaskChange};
use agency_proto::view::{RequestKind, RequestTurn, ThreadMessage, WorkStatus};
use agency_proto::{
    AccountKey, Device, DeviceChange, DeviceOp, Envelope, EnvelopeId, EnvelopeKind, Id, Kind,
    Payload, RuntimeDecision, Signed, TeamView, Timestamp,
};
use async_trait::async_trait;
use common::{alice_on, for_bob, hardware_device, id, joined_bob, memory_runtime, node, post};
use common::{Running, ENVELOPES, TOKEN};
use reqwest::StatusCode;
use serde_json::json;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};

/// What the runtime does with a decision it is handed.
#[derive(Clone, Copy, Debug)]
enum Call {
    Answers,
    /// Carries it out and gives no answer in time.
    Silent,
    /// Gives no answer in time, and carries it out when the test says `land`.
    Late,
    /// What came late is carried out now, just before this call is.
    LandsFirst,
    /// What came late is carried out now, and this call is refused.
    LandsAndRefuses,
    Refuses(u16),
    Down,
    /// What came late is carried out now, and the node stops before this call is.
    LandsAndHangs,
    /// Carries it out, and the node stops before it is told.
    Hangs,
    /// The node stops before the runtime does anything.
    HangsIdle,
}

#[derive(Default)]
struct State {
    next: VecDeque<Call>,
    calls: Vec<String>,
    thread: Vec<ThreadMessage>,
    is_team_s_turn: bool,
    is_block_cleared: bool,
    /// A call that is to land, and when it came: the harness writes that time.
    late: Option<(RuntimeDecision, Timestamp)>,
    /// The view as it was last read, until the next call.
    kept: Option<TeamView>,
    /// The view is not shown when the node looks for a decision, and is when it asks who the addressee is.
    looks_fail: bool,
}

/// A runtime that keeps the thread of `r-1` and answers as the reference harness does: the very same answer again, with
/// nothing after it, writes nothing, and a judgement on a cleared block is 404.
struct Harness {
    inner: Arc<dyn TeamRuntime>,
    clock: OnceLock<ManualClock>,
    state: Mutex<State>,
}

fn silent() -> RuntimeError {
    RuntimeError {
        status: 503,
        message: format!("{} 20 seconds", RuntimeError::STALL_PREFIX),
    }
}

fn refusal(status: u16) -> RuntimeError {
    RuntimeError {
        status,
        message: "no".into(),
    }
}

impl Harness {
    fn now(&self) -> Timestamp {
        use agency_core::ports::Clock;
        let now = self.clock.get().unwrap().now();
        Timestamp::parse(&agency_proto::clock::format(now)).unwrap()
    }

    fn says(&self, from: &str, by: Option<Id>, payload: &Payload, at: Timestamp) {
        let message = ThreadMessage {
            from: from.into(),
            text: payload.text.clone(),
            choice: payload.choice.clone(),
            by,
            at,
        };
        self.state.lock().unwrap().thread.push(message);
    }

    /// An agent of the team writes in the request, which is the addressee's turn again.
    fn agent_replies(&self) {
        self.says("dev", None, &words("Both are there now"), self.now());
        self.state.lock().unwrap().is_team_s_turn = false;
    }

    fn land(&self) {
        let late = self.state.lock().unwrap().late.take();
        let (decision, at) = late.expect("a call came late");
        self.carry_out(&decision, at).unwrap();
    }

    fn carry_out(&self, decision: &RuntimeDecision, at: Timestamp) -> Result<(), RuntimeError> {
        if decision.kind == EnvelopeKind::Judge {
            let mut state = self.state.lock().unwrap();
            let was_cleared = std::mem::replace(&mut state.is_block_cleared, true);
            return match was_cleared {
                true => Err(refusal(404)),
                false => Ok(()),
            };
        }
        let is_same = self
            .state
            .lock()
            .unwrap()
            .thread
            .last()
            .is_some_and(|last| {
                last.by.as_ref() == Some(&decision.by)
                    && (&last.text, &last.choice)
                        == (&decision.payload.text, &decision.payload.choice)
            });
        if !is_same {
            self.says("owner", Some(decision.by.clone()), &decision.payload, at);
        }
        self.state.lock().unwrap().is_team_s_turn = true;
        Ok(())
    }

    async fn called(
        &self,
        name: String,
        decision: Option<RuntimeDecision>,
    ) -> Result<(), RuntimeError> {
        let call = {
            let mut state = self.state.lock().unwrap();
            state.calls.push(name);
            state.next.pop_front().unwrap_or(Call::Answers)
        };
        let carried = || {
            let one = decision.as_ref();
            one.map_or(Ok(()), |one| self.carry_out(one, self.now()))
        };
        match call {
            Call::Answers => carried(),
            Call::Silent => carried().and(Err(silent())),
            Call::Late => {
                let at = self.now();
                self.state.lock().unwrap().late = decision.map(|one| (one, at));
                Err(silent())
            }
            Call::LandsFirst => {
                self.land();
                carried()
            }
            Call::LandsAndRefuses => {
                self.land();
                Err(refusal(404))
            }
            Call::Refuses(status) => Err(refusal(status)),
            Call::Down => Err(refusal(503)),
            Call::LandsAndHangs => {
                self.land();
                std::future::pending().await
            }
            Call::Hangs => {
                carried()?;
                std::future::pending().await
            }
            Call::HangsIdle => std::future::pending().await,
        }
    }

    fn looked(&self) -> Result<(), RuntimeError> {
        match self.state.lock().unwrap().looks_fail {
            true => Err(refusal(503)),
            false => Ok(()),
        }
    }

    async fn kept(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        let kept = self.state.lock().unwrap().kept.clone();
        let view = match kept {
            Some(view) => view,
            None => self.shown(team).await?,
        };
        self.state.lock().unwrap().kept = Some(view.clone());
        Ok(view)
    }

    async fn shown(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        let mut view = self.inner.view(team).await?;
        let state = self.state.lock().unwrap();
        view.requests.retain(|one| match one.kind {
            RequestKind::PendingDecision => !state.is_block_cleared,
            _ => true,
        });
        for request in view.requests.iter_mut().filter(|one| one.id == "r-1") {
            request.thread = (!state.thread.is_empty()).then(|| state.thread.clone());
            request.waiting = state.is_team_s_turn.then_some(RequestTurn::Team);
        }
        Ok(view)
    }

    fn calls(&self) -> usize {
        self.state.lock().unwrap().calls.len()
    }

    /// How often the member's words stand in the request.
    fn times(&self) -> usize {
        let state = self.state.lock().unwrap();
        state.thread.iter().filter(|one| one.by.is_some()).count()
    }
}

#[async_trait]
impl PartialRuntime for Harness {
    async fn view(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        let mut view = self.kept(team).await?;
        view.requests.retain(|one| one.waits_for_addressee());
        Ok(view)
    }

    async fn view_with_team_turn(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        self.looked()?;
        self.kept(team).await
    }

    async fn view_anew(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        self.looked()?;
        self.state.lock().unwrap().kept = None;
        self.kept(team).await
    }

    async fn talk_setup(
        &self,
        team: &HostedTeam,
    ) -> Result<agency_core::talk_check::TalkSetup, RuntimeError> {
        self.inner.talk_setup(team).await
    }

    async fn decide(
        &self,
        _team: &HostedTeam,
        decision: RuntimeDecision,
    ) -> Result<(), RuntimeError> {
        let answer = self.called("decide".into(), Some(decision)).await;
        self.state.lock().unwrap().kept = None;
        answer
    }

    async fn prioritize(
        &self,
        _team: &HostedTeam,
        _target: &str,
        _priority: PriorityChoice,
        _by: &Id,
        _by_participant: Option<&str>,
    ) -> Result<(), RuntimeError> {
        self.called("prioritize".into(), None).await
    }

    async fn create_ticket(
        &self,
        _team: &HostedTeam,
        ticket: agency_proto::create_ticket::NewTicket,
    ) -> Result<agency_proto::create_ticket::TicketCreated, RuntimeError> {
        self.called(ticket.id.as_str().into(), None).await?;
        Ok(agency_proto::create_ticket::TicketCreated {
            reference: "app#11".into(),
        })
    }

    async fn change_task(
        &self,
        _team: &HostedTeam,
        change: TaskChange,
    ) -> Result<(), RuntimeError> {
        self.called(change.op().into(), None).await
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
        since: &Timestamp,
        limit: u32,
    ) -> Result<agency_proto::activity::Activity, RuntimeError> {
        self.inner.activity(team, since, limit).await
    }
}

/// Alice's node with her team on `harness`, and a device of hers whose words the team takes.
struct Here {
    alice: Running,
    harness: Arc<Harness>,
    memory: Arc<Mutex<agency_adapters::memory::MemoryRuntimeState>>,
    key: AccountKey,
}

async fn here(calls: &[Call]) -> Here {
    let (inner, memory) = memory_runtime();
    let harness = Arc::new(Harness {
        inner,
        clock: OnceLock::new(),
        state: Mutex::new(State {
            next: calls.iter().copied().collect(),
            ..State::default()
        }),
    });
    let alice = alice_on(node("alice", harness.clone()).await, &memory);
    harness.clock.set(alice.clock.clone()).ok().unwrap();
    let pending = ("app#14".into(), "Which key?".into());
    memory.lock().unwrap().pending.push(pending);
    let key = hardware_device(&alice).await;
    Here {
        alice,
        harness,
        memory,
        key,
    }
}

fn words(text: &str) -> Payload {
    Payload {
        text: text.into(),
        choice: None,
        seen: None,
    }
}

fn signed(
    by: &Running,
    key: &AccountKey,
    kind: EnvelopeKind,
    target: &str,
    payload: Payload,
) -> Signed<Envelope> {
    let envelope = Envelope {
        id: EnvelopeId::from_bytes([7; 16]),
        kind,
        org: id("acme"),
        team: id("app"),
        target: target.into(),
        payload,
        account: by.node.account(),
        at: by.node.now_text(),
    };
    Signed::sign(Kind::Envelope, envelope, key.public().device_id(), key).unwrap()
}

type Told = Result<Accepted, (ErrorKind, Option<RefusalCode>)>;

const NOT_KNOWN: Told = Err((ErrorKind::Conflict, Some(RefusalCode::EnvelopeCutShort)));
const COME_AGAIN: Told = Err((ErrorKind::Unavailable, None));

impl Here {
    fn reply(&self) -> Signed<Envelope> {
        let payload = words("Show me both");
        signed(&self.alice, &self.key, EnvelopeKind::Answer, "r-1", payload)
    }

    fn judgement(&self) -> Signed<Envelope> {
        let payload = words("Take the new one");
        signed(
            &self.alice,
            &self.key,
            EnvelopeKind::Judge,
            "app#14",
            payload,
        )
    }

    /// One try, a minute after the last.
    async fn tried(&self, signed: &Signed<Envelope>) -> Told {
        self.alice.clock.advance(Duration::minutes(1));
        let (org, team) = (id("acme"), id("app"));
        accept_envelope(&self.alice.node, &org, &team, signed.clone())
            .await
            .map_err(|error| (error.kind, error.code))
    }

    /// A try in which the node stops while the runtime has the decision.
    async fn stopped(&mut self, signed: &Signed<Envelope>) {
        let before = self.harness.calls();
        {
            let trying = self.tried(signed);
            tokio::pin!(trying);
            let asked = async {
                while self.harness.calls() == before {
                    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                }
            };
            tokio::select! {
                told = &mut trying => panic!("the node was not stopped: {told:?}"),
                () = asked => {}
            }
        }
        self.alice.restart().await;
    }

    fn looks_fail(&self, fail: bool) {
        self.harness.state.lock().unwrap().looks_fail = fail;
    }
}

#[tokio::test]
async fn a_reply_that_took_effect_is_found_right_after_the_call_without_an_answer() {
    let here = here(&[Call::Silent]).await;
    let reply = here.reply();
    assert_eq!(here.tried(&reply).await, Ok(Accepted::Applied));
    assert_eq!(here.tried(&reply).await, Ok(Accepted::Duplicate));
    assert_eq!((here.harness.calls(), here.harness.times()), (1, 1));
}

/// The decision record has one line for it, with the time the request was raised, as for one that was answered at once.
#[tokio::test]
async fn a_reply_that_was_found_is_in_the_decision_record_once() {
    let here = here(&[Call::Silent]).await;
    let reply = here.reply();
    here.tried(&reply).await.unwrap();
    here.tried(&reply).await.unwrap();
    let dir = here.alice.data_dir().join("audit/acme/app");
    let lines: Vec<serde_json::Value> = std::fs::read_dir(dir)
        .unwrap()
        .flat_map(|file| {
            let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
            text.lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["id"], json!(reply.body.id));
}

/// The harness would write the same words again, since they are no longer the last ones.
#[tokio::test]
async fn words_stand_there_once_when_the_team_replied_before_the_next_try() {
    for restarts in [false, true] {
        let mut here = here(&[Call::Silent]).await;
        let reply = here.reply();
        here.looks_fail(true);
        assert_eq!(here.tried(&reply).await, COME_AGAIN);
        here.looks_fail(false);
        here.harness.agent_replies();
        if restarts {
            here.alice.restart().await;
        }
        assert_eq!(here.tried(&reply).await, Ok(Accepted::Applied));
        assert_eq!((here.harness.calls(), here.harness.times()), (1, 1));
    }
}

#[tokio::test]
async fn a_reply_that_lands_late_is_found_before_the_next_try() {
    let here = here(&[Call::Late]).await;
    let reply = here.reply();
    assert_eq!(here.tried(&reply).await, COME_AGAIN);
    here.harness.land();
    here.harness.agent_replies();
    assert_eq!(here.tried(&reply).await, Ok(Accepted::Applied));
    assert_eq!((here.harness.calls(), here.harness.times()), (1, 1));
}

/// What a runtime without ids has to do: the very same answer again, with nothing after it, changes nothing.
#[tokio::test]
async fn a_reply_that_lands_between_the_look_and_the_next_call_stands_there_once() {
    let here = here(&[Call::Late, Call::LandsFirst]).await;
    let reply = here.reply();
    assert_eq!(here.tried(&reply).await, COME_AGAIN);
    assert_eq!(here.tried(&reply).await, Ok(Accepted::Applied));
    assert_eq!((here.harness.calls(), here.harness.times()), (2, 1));
}

/// Words that say the same were there before this reply was made: they are not taken for it.
#[tokio::test]
async fn a_reply_that_never_arrived_is_handed_over_again() {
    for were_said_before in [false, true] {
        let here = here(&[Call::Late, Call::Down]).await;
        let reply = here.reply();
        if were_said_before {
            let by = Some(here.alice.node.account());
            here.harness
                .says("owner", by, &reply.body.payload, here.harness.now());
            here.harness.agent_replies();
        }
        assert_eq!(here.tried(&reply).await, COME_AGAIN);
        assert_eq!(here.tried(&reply).await, COME_AGAIN);
        assert_eq!(here.tried(&reply).await, Ok(Accepted::Applied));
        let times = 1 + usize::from(were_said_before);
        assert_eq!((here.harness.calls(), here.harness.times()), (3, times));
    }
}

/// The words may stand there already, and the harness would write them again after the team's reply.
#[tokio::test]
async fn a_reply_is_not_handed_over_again_while_the_view_does_not_come() {
    let here = here(&[Call::Late]).await;
    let reply = here.reply();
    assert_eq!(here.tried(&reply).await, COME_AGAIN);
    here.looks_fail(true);
    assert_eq!(here.tried(&reply).await, COME_AGAIN);
    assert_eq!(here.harness.calls(), 1);
    here.looks_fail(false);
    assert_eq!(here.tried(&reply).await, Ok(Accepted::Applied));
    assert_eq!(here.harness.calls(), 2);
}

/// Its request is gone, so a later try is refused; whether the first call did that, nobody can know.
#[tokio::test]
async fn a_judgement_that_cleared_the_block_is_not_told_as_refused() {
    let here = here(&[Call::Silent]).await;
    let judgement = here.judgement();
    assert_eq!(here.tried(&judgement).await, COME_AGAIN);
    assert_eq!(here.tried(&judgement).await, NOT_KNOWN);
    assert_eq!(here.tried(&judgement).await, NOT_KNOWN);
    assert_eq!(here.harness.calls(), 1);
}

#[tokio::test]
async fn a_judgement_whose_block_still_waits_is_handed_over_again() {
    let here = here(&[Call::Late]).await;
    let judgement = here.judgement();
    assert_eq!(here.tried(&judgement).await, COME_AGAIN);
    assert_eq!(here.tried(&judgement).await, Ok(Accepted::Applied));
    assert_eq!(here.harness.calls(), 2);
}

#[tokio::test]
async fn a_refusal_after_a_call_without_an_answer_is_never_told_as_one() {
    for restarts in [false, true] {
        let mut here = here(&[Call::Late, Call::Down, Call::Refuses(400)]).await;
        let reply = here.reply();
        for _ in 0..2 {
            assert_eq!(here.tried(&reply).await, COME_AGAIN);
            if restarts {
                here.alice.restart().await;
            }
        }
        assert_eq!(here.tried(&reply).await, NOT_KNOWN);
        assert_eq!(here.tried(&reply).await, NOT_KNOWN);
        assert_eq!(here.harness.calls(), 3, "it is not handed over again");
    }
}

/// The runtime refuses a second call of what the first one did, and the view shows that it did.
#[tokio::test]
async fn a_refusal_of_what_took_effect_is_told_as_delivered() {
    let here = here(&[Call::Late, Call::LandsAndRefuses]).await;
    let reply = here.reply();
    assert_eq!(here.tried(&reply).await, COME_AGAIN);
    assert_eq!(here.tried(&reply).await, Ok(Accepted::Applied));
    assert_eq!(here.harness.times(), 1);
}

/// A runtime that said it cannot act did not act.
#[tokio::test]
async fn a_refusal_after_a_runtime_that_was_down_is_told_as_one() {
    let here = here(&[Call::Down, Call::Refuses(400)]).await;
    let reply = here.reply();
    assert_eq!(here.tried(&reply).await, COME_AGAIN);
    let refused = Err((ErrorKind::BadRequest, None));
    assert_eq!(here.tried(&reply).await, refused);
}

#[tokio::test]
async fn a_reply_the_runtime_had_when_the_node_stopped_is_delivered() {
    let mut here = here(&[Call::Hangs]).await;
    let reply = here.reply();
    here.stopped(&reply).await;
    here.harness.agent_replies();
    here.looks_fail(true);
    assert_eq!(here.tried(&reply).await, COME_AGAIN);
    here.looks_fail(false);
    assert_eq!(here.tried(&reply).await, Ok(Accepted::Applied));
    assert_eq!((here.harness.calls(), here.harness.times()), (1, 1));
}

#[tokio::test]
async fn a_reply_that_is_not_there_after_a_stop_is_not_handed_over_again() {
    let mut here = here(&[Call::HangsIdle]).await;
    let reply = here.reply();
    here.stopped(&reply).await;
    for _ in 0..2 {
        assert_eq!(here.tried(&reply).await, NOT_KNOWN);
    }
    assert_eq!((here.harness.calls(), here.harness.times()), (1, 0));
}

/// The first call lands during the second, in which the node stops: it is looked for since the first.
#[tokio::test]
async fn a_reply_of_an_earlier_call_is_found_after_a_stop_in_a_later_one() {
    let mut here = here(&[Call::Late, Call::LandsAndHangs]).await;
    let reply = here.reply();
    assert_eq!(here.tried(&reply).await, COME_AGAIN);
    here.stopped(&reply).await;
    assert_eq!(here.tried(&reply).await, Ok(Accepted::Applied));
    assert_eq!((here.harness.calls(), here.harness.times()), (2, 1));
}

fn of_each_other_kind(here: &Here) -> Vec<Signed<Envelope>> {
    let change = |choice: &str| Payload {
        text: String::new(),
        choice: Some(choice.into()),
        seen: Some(Seen {
            status: WorkStatus::Next,
            assignee: None,
        }),
    };
    let priority = Payload {
        seen: None,
        ..change("high")
    };
    [
        (EnvelopeKind::Prioritize, priority),
        (EnvelopeKind::CreateTicket, words("Fix the link")),
        (EnvelopeKind::SetStatus, change("inProgress")),
        (EnvelopeKind::Assign, change("dev")),
    ]
    .into_iter()
    .map(|(kind, payload)| signed(&here.alice, &here.key, kind, "app#10", payload))
    .collect()
}

/// The runtime does each of these once for its id, however often it is called.
#[tokio::test]
async fn a_ticket_and_a_task_s_change_are_handed_over_again_after_no_answer_and_after_a_stop() {
    for kind in 1..4 {
        let mut here = here(&[Call::Silent, Call::HangsIdle]).await;
        let signed = of_each_other_kind(&here).swap_remove(kind);
        assert_eq!(here.tried(&signed).await, COME_AGAIN);
        here.stopped(&signed).await;
        assert_eq!(here.tried(&signed).await, Ok(Accepted::Applied));
        assert_eq!(here.tried(&signed).await, Ok(Accepted::Duplicate));
        assert_eq!(here.harness.calls(), 3);
    }
}

/// The runtime is given no id with a priority: one handed over again after a stop would write over what somebody set on
/// the board since.
#[tokio::test]
async fn a_priority_is_handed_over_again_after_no_answer_and_not_after_a_stop() {
    let mut here = here(&[Call::Silent, Call::HangsIdle]).await;
    let signed = of_each_other_kind(&here).swap_remove(0);
    assert_eq!(here.tried(&signed).await, COME_AGAIN);
    here.stopped(&signed).await;
    for _ in 0..2 {
        assert_eq!(here.tried(&signed).await, NOT_KNOWN);
    }
    assert_eq!(here.harness.calls(), 2, "the runtime is not asked again");
}

#[tokio::test]
async fn no_other_decision_is_told_as_refused_after_a_call_without_an_answer() {
    for kind in 0..4 {
        let here = here(&[Call::Silent, Call::Refuses(400)]).await;
        let signed = of_each_other_kind(&here).swap_remove(kind);
        assert_eq!(here.tried(&signed).await, COME_AGAIN);
        assert_eq!(here.tried(&signed).await, NOT_KNOWN);
    }
}

async fn kept_by(node: &Running, signed: &Signed<Envelope>) {
    let request = post(node, ENVELOPES, &json!({ "envelope": signed }));
    let response = request.header("x-agency-token", TOKEN).send().await;
    assert_eq!(response.unwrap().status(), StatusCode::ACCEPTED);
}

fn state_at(node: &Running) -> DecisionState {
    let log = agency_core::client::decision_log(&node.node, None).unwrap();
    log.entries.into_iter().next().unwrap().state
}

/// Every try of `from`'s outbox within the next minutes, with the clocks of `nodes` moved on together.
async fn tried_for_minutes(from: &Running, nodes: &[&Running]) {
    for _ in 0..8 {
        deliver_due(&from.node).await.unwrap();
        for node in nodes {
            node.clock.advance(Duration::minutes(2));
        }
    }
}

/// A phone of bob's, whose key alice's node (the org's root) signs into the definition and sends to his.
async fn phone_of_bob(alice: &Running, bob: &Running) -> AccountKey {
    let key = hardware_device(bob).await;
    let held = pending_root::waiting(&alice.node).unwrap();
    let ids: Vec<String> = held.into_iter().map(|one| one.id).collect();
    alice.root_keys.ask_presence(true);
    pending_root::sign_held(&alice.node, &id("acme"), &ids)
        .await
        .unwrap();
    deliver_due(&alice.node).await.unwrap();
    key
}

#[tokio::test]
async fn the_person_on_another_node_is_told_what_was_found() {
    let here = here(&[Call::Late]).await;
    let bob = joined_bob(&here.alice).await;
    for_bob(&here.alice, &here.memory, "r-1");
    let key = phone_of_bob(&here.alice, &bob).await;
    agency_core::views::refresh(&bob.node).await.unwrap();
    let reply = signed(&bob, &key, EnvelopeKind::Answer, "r-1", words("Both"));
    kept_by(&bob, &reply).await;
    deliver_due(&bob.node).await.unwrap();
    assert!(!matches!(state_at(&bob), DecisionState::Refused { .. }));
    here.harness.land();
    here.harness.agent_replies();
    for node in [&here.alice, &bob] {
        node.clock.advance(Duration::minutes(2));
    }
    deliver_due(&bob.node).await.unwrap();
    assert!(bob.node.store().pending_parcels().unwrap().is_empty());
    let state = state_at(&bob);
    assert!(!matches!(state, DecisionState::Refused { .. }), "{state:?}");
    assert_eq!((here.harness.calls(), here.harness.times()), (1, 1));
}

#[tokio::test]
async fn the_person_on_this_node_is_told_that_it_is_not_known() {
    let here = here(&[Call::Silent]).await;
    kept_by(&here.alice, &here.judgement()).await;
    tried_for_minutes(&here.alice, &[&here.alice]).await;
    let state = state_at(&here.alice);
    let DecisionState::Refused { code, .. } = &state else {
        panic!("{state:?}");
    };
    assert_eq!(code.as_deref(), Some("envelopeCutShort"));
}

/// A change of alice's devices, signed by `phone`, which her node takes.
async fn device_change(here: &Here, phone: &AccountKey, op: DeviceOp) {
    let change = DeviceChange {
        org: id("acme"),
        account: here.alice.node.account(),
        op,
        at: here.harness.now(),
    };
    let signed = Signed::sign(Kind::Device, change, phone.public().device_id(), phone).unwrap();
    let request = post(&here.alice, "/api/devices/changes", &json!(signed));
    let response = request.header("x-agency-token", TOKEN).send().await;
    assert_eq!(response.unwrap().status(), StatusCode::OK);
}

/// This node refuses the next try before it reads what became of the first: the device is no longer its person's.
#[tokio::test]
async fn a_try_that_is_refused_for_its_device_does_not_say_that_the_first_did_nothing() {
    let mut here = here(&[Call::Silent]).await;
    let phone = std::mem::replace(&mut here.key, AccountKey::generate());
    let (laptop, now) = (here.key.public(), here.harness.now());
    let device = Box::new(Device::new(
        laptop.device_id(),
        "Laptop".into(),
        laptop.clone(),
        now,
    ));
    device_change(&here, &phone, DeviceOp::Add { device }).await;
    kept_by(&here.alice, &of_each_other_kind(&here).swap_remove(0)).await;
    deliver_due(&here.alice.node).await.unwrap();
    assert_eq!(here.harness.calls(), 1);
    let device = laptop.device_id();
    device_change(&here, &phone, DeviceOp::Remove { device }).await;
    tried_for_minutes(&here.alice, &[&here.alice]).await;
    assert_eq!(here.harness.calls(), 1, "the runtime is not asked again");
    let state = state_at(&here.alice);
    let DecisionState::Refused { code, .. } = &state else {
        panic!("{state:?}");
    };
    assert_eq!(code.as_deref(), Some("envelopeCutShort"));
}
