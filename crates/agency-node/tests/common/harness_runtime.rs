//! A team's runtime that keeps the thread of a request and answers as the reference harness does, or gives no answer, and
//! the decisions that alice's node hands it.
use super::{alice_on, hardware_device, id, memory_runtime, node, post, Running, ENVELOPES, TOKEN};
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
    AccountKey, DeviceChange, DeviceOp, Envelope, EnvelopeId, EnvelopeKind, Id, Kind, Payload,
    RuntimeDecision, Signed, TeamView, Timestamp,
};
use async_trait::async_trait;
use reqwest::StatusCode;
use serde_json::json;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};

/// What the runtime does with a decision it is handed.
#[derive(Clone, Copy, Debug)]
pub enum Call {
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
pub struct State {
    pub next: VecDeque<Call>,
    pub calls: Vec<String>,
    pub thread: Vec<ThreadMessage>,
    pub is_team_s_turn: bool,
    pub is_block_cleared: bool,
    /// A call that is to land, and when it came: the harness writes that time.
    pub late: Option<(RuntimeDecision, Timestamp)>,
    /// The view as it was last read, until the next call.
    pub kept: Option<TeamView>,
    /// The view is not shown when the node looks for a decision, and is when it asks who the addressee is.
    pub looks_fail: bool,
}

/// A runtime that keeps the thread of `r-1` and answers as the reference harness does: the very same answer again, with
/// nothing after it, writes nothing, and a judgement on a cleared block is 404.
pub struct Harness {
    pub inner: Arc<dyn TeamRuntime>,
    pub clock: OnceLock<ManualClock>,
    pub state: Mutex<State>,
}

pub fn silent() -> RuntimeError {
    RuntimeError {
        status: 503,
        message: format!("{} 20 seconds", RuntimeError::STALL_PREFIX),
    }
}

pub fn refusal(status: u16) -> RuntimeError {
    RuntimeError {
        status,
        message: "no".into(),
    }
}

impl Harness {
    pub fn now(&self) -> Timestamp {
        use agency_core::ports::Clock;
        let now = self.clock.get().unwrap().now();
        Timestamp::parse(&agency_proto::clock::format(now)).unwrap()
    }

    pub fn says(&self, from: &str, by: Option<Id>, payload: &Payload, at: Timestamp) {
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
    pub fn agent_replies(&self) {
        self.says("dev", None, &words("Both are there now"), self.now());
        self.state.lock().unwrap().is_team_s_turn = false;
    }

    pub fn land(&self) {
        let late = self.state.lock().unwrap().late.take();
        let (decision, at) = late.expect("a call came late");
        self.carry_out(&decision, at).unwrap();
    }

    pub fn carry_out(&self, decision: &RuntimeDecision, at: Timestamp) -> Result<(), RuntimeError> {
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

    pub async fn called(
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

    pub fn looked(&self) -> Result<(), RuntimeError> {
        match self.state.lock().unwrap().looks_fail {
            true => Err(refusal(503)),
            false => Ok(()),
        }
    }

    pub async fn kept(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        let kept = self.state.lock().unwrap().kept.clone();
        let view = match kept {
            Some(view) => view,
            None => self.shown(team).await?,
        };
        self.state.lock().unwrap().kept = Some(view.clone());
        Ok(view)
    }

    pub async fn shown(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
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

    pub fn calls(&self) -> usize {
        self.state.lock().unwrap().calls.len()
    }

    /// How often the member's words stand in the request.
    pub fn times(&self) -> usize {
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
pub struct Here {
    pub alice: Running,
    pub harness: Arc<Harness>,
    pub memory: Arc<Mutex<agency_adapters::memory::MemoryRuntimeState>>,
    pub key: AccountKey,
}

pub async fn here(calls: &[Call]) -> Here {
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

pub fn words(text: &str) -> Payload {
    Payload {
        text: text.into(),
        choice: None,
        seen: None,
    }
}

pub fn signed(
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

pub type Told = Result<Accepted, (ErrorKind, Option<RefusalCode>)>;

pub const NOT_KNOWN: Told = Err((ErrorKind::Conflict, Some(RefusalCode::EnvelopeCutShort)));
pub const COME_AGAIN: Told = Err((ErrorKind::Unavailable, None));

impl Here {
    pub fn reply(&self) -> Signed<Envelope> {
        let payload = words("Show me both");
        signed(&self.alice, &self.key, EnvelopeKind::Answer, "r-1", payload)
    }

    pub fn judgement(&self) -> Signed<Envelope> {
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
    pub async fn tried(&self, signed: &Signed<Envelope>) -> Told {
        self.alice.clock.advance(Duration::minutes(1));
        let (org, team) = (id("acme"), id("app"));
        accept_envelope(&self.alice.node, &org, &team, signed.clone())
            .await
            .map_err(|error| (error.kind, error.code))
    }

    /// A try in which the node stops while the runtime has the decision.
    pub async fn stopped(&mut self, signed: &Signed<Envelope>) {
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

    pub fn looks_fail(&self, fail: bool) {
        self.harness.state.lock().unwrap().looks_fail = fail;
    }
}

pub fn of_each_other_kind(here: &Here) -> Vec<Signed<Envelope>> {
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

pub async fn kept_by(node: &Running, signed: &Signed<Envelope>) {
    let request = post(node, ENVELOPES, &json!({ "envelope": signed }));
    let response = request.header("x-agency-token", TOKEN).send().await;
    assert_eq!(response.unwrap().status(), StatusCode::ACCEPTED);
}

pub fn state_at(node: &Running) -> DecisionState {
    let log = agency_core::client::decision_log(&node.node, None).unwrap();
    log.entries.into_iter().next().unwrap().state
}

/// Every try of `from`'s outbox within the next minutes, with the clocks of `nodes` moved on together.
pub async fn tried_for_minutes(from: &Running, nodes: &[&Running]) {
    for _ in 0..8 {
        deliver_due(&from.node).await.unwrap();
        for node in nodes {
            node.clock.advance(Duration::minutes(2));
        }
    }
}

/// A phone of bob's, whose key alice's node (the org's root) signs into the definition and sends to his.
pub async fn phone_of_bob(alice: &Running, bob: &Running) -> AccountKey {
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

/// A change of alice's devices, signed by `phone`, which her node takes.
pub async fn device_change(here: &Here, phone: &AccountKey, op: DeviceOp) {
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
