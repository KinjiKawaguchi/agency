//! A team runtime (`TeamRuntime`) that keeps its requests, decisions, messages and conversations in memory.
use super::node_writes::{NodeWriteCall, NodeWriteSent, NodeWrites};
use agency_core::config::HostedTeam;
use agency_core::ports::NodeWriteError;
use agency_core::ports::TeamRuntime;
use agency_proto::activity::{Activity, ActivityEvent};
use agency_proto::agent_tools::{
    AgentClose, AgentReply, AgentTalkReply, Ask, AskKind, Asked, TalkReplied, ASK_OP, CLOSE_OP,
    REPLY_OP, TALK_REPLY_OP,
};
use agency_proto::prioritize::PriorityChoice;
use agency_proto::runtime::{Describe, RuntimeError, WriteId};
use agency_proto::view::{
    AnswerWith, EpicForecast, PersonStatus, Request, RequestKind, RequestOption, RequestTurn,
    ThreadMessage,
};
use agency_proto::{clock, EnvelopeKind, Id, RuntimeDecision, TeamView, Timestamp, TokenUsage};
use async_trait::async_trait;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// A team runtime that keeps its requests in memory and records the decisions applied to them.
#[derive(Default, Debug)]
pub struct MemoryRuntimeState {
    /// Requests waiting for an answer: (id, title).
    pub requests: Vec<(String, String)>,
    /// The runtime name a request is addressed to (`to`), by request id; absent for the team's owner.
    pub to: BTreeMap<String, String>,
    /// Board items waiting for a decision (`pendingDecision`, judged by their item reference): (ref, title).
    pub pending: Vec<(String, String)>,
    /// The people the view shows.
    pub people: Vec<PersonStatus>,
    /// The epics the view shows.
    pub epics: Vec<EpicForecast>,
    pub applied: Vec<RuntimeDecision>,
    /// Whether `decide` moves an answered request out of its decider's view (the turn becomes the team's), as the reference runtime
    /// does. Off, it only records the decision and the request keeps waiting; a test of what the node does about a second decision
    /// on an answered request turns it on, since then the node's addressee check is the only guard.
    pub moves_turn_on_decide: bool,
    /// How many of the next decisions it takes and gives no answer to in time, as a harness does on a busy machine.
    pub decide_answers_lost: u32,
    /// The priorities it was asked to set, in order: the ticket's target, the choice, and `by`. It takes
    /// every one; `unprioritizable` makes it refuse.
    pub prioritized: Vec<(String, PriorityChoice, Id)>,
    /// Whether it answers 404 to `prioritize`, like a runtime that does not list the op.
    pub unprioritizable: bool,
    /// The tickets it was asked to move, in order: the ticket's target, the status, and the agent that asked. It takes
    /// every one while it reports tickets, and answers 404 like a runtime without `moveTicket` otherwise.
    pub moved: Vec<(String, agency_proto::view::WorkStatus, String)>,
    /// The tickets it made, in order, each with the ref it gave: one for each envelope id, as the runtime promises.
    pub created: Vec<(agency_proto::create_ticket::NewTicket, String)>,
    /// How many `createTicket` calls it still answers 503 to after it made the ticket, like a runtime whose
    /// answer was lost; the same id again gives the same ref and makes nothing.
    pub create_answers_lost: u32,
    /// Whether it answers 404 to `createTicket`, like a runtime that does not list the op.
    pub cannot_create: bool,
    /// The changes of a task's status or assignee it completed, in order: one for each envelope id. It takes
    /// them while it reports tickets, and answers 404 like a runtime without the ops otherwise.
    pub changed: Vec<agency_proto::ticket_change::TaskChange>,
    /// How many of the next changes it applies whose answer is lost: it answers 503 after applying.
    pub change_answers_lost: u32,
    /// The participant metrics it reports, with `days` set to the range asked for, and its own time zone as
    /// it is; `None` answers 404 like a runtime without `participantMetrics`. The ranges and time zones
    /// asked for are in `participant_asks`.
    pub participants: Option<agency_proto::participant_metrics::ParticipantMetrics>,
    pub participant_asks: Vec<(u32, i32)>,
    /// What `members` answers for a team, by its id; a team not named answers 404, like a runtime without `members`.
    pub members: BTreeMap<Id, Result<agency_proto::runtime_members::RuntimeMembers, RuntimeError>>,
    /// The usage it reports, with `days` set to the range asked for; `None` answers 404 like a runtime
    /// without `tokenUsage`.
    pub usage: Option<TokenUsage>,
    /// The ranges `token_usage` was asked for.
    pub usage_days: Vec<u32>,
    /// The events it reports, oldest first; `None` answers 404 like a runtime without `activity`. A read
    /// gets the events after its `since`, cut at its `limit`.
    pub activity: Option<Vec<ActivityEvent>>,
    /// What `activity` was asked for: `since` and `limit`.
    pub activity_asked: Vec<(Timestamp, u32)>,
    /// What `tickets` answers, given as the asked team's; `None` answers 404, as a runtime that does not
    /// report tickets.
    pub tickets: Option<Result<agency_proto::tickets::Tickets, RuntimeError>>,
    /// What `talkSettings` answers; `None` when the runtime does not list that op.
    pub talk_settings: Option<agency_proto::talk_settings::TalkSettingsReport>,
    /// The messages it was handed, in order. It takes every one; `takes_no_messages` makes it answer 404 to both ops.
    pub messages: Vec<agency_proto::conversation::RuntimeMessage>,
    pub takes_no_messages: bool,
    /// What `message` answers instead of taking it, when set: a runtime's own refusal.
    pub refuses_message: Option<RuntimeError>,
    /// How long `message` takes before it answers, as a slow harness does.
    pub message_delay: Option<std::time::Duration>,
    /// What `conversation` answers, as the asked team's: every entry after the cursor, which is an entry's index.
    pub conversation: Vec<agency_proto::conversation::ConversationEntry>,
    /// The team's label its view gives; the team's id when `None`.
    pub label: Option<String>,
    /// The requests agents filed with `ask`, shown in the view after the others, with their threads.
    pub asked: Vec<Request>,
    /// The answers given with `talkReply`, in order: the message, the agent, and the text.
    pub talk_replies: Vec<(agency_proto::EnvelopeId, String, String)>,
    /// Whether it answers 404 to `ask`, `reply` and `talkReply`, like a runtime that lists none of them.
    pub takes_no_agent_ops: bool,
    /// What the three answer instead, when set: a runtime's own refusal.
    pub refuses_agent_op: Option<RuntimeError>,
    /// Whether `talkReply` holds every answer back, as a runtime does with one that looks like a secret.
    pub holds_talk_replies: bool,
    /// The agent messages handed to it (`agentMessage`), which it takes unless `takes_no_agent_ops` or `refuses_agent_op`.
    pub agent_messages: Vec<agency_proto::agent_message::RuntimeMessageFromAgent>,
    /// A gate `agentMessage` waits at before it takes the message, as a slow harness does: it says it has come, then
    /// waits to be let through. Neither side depends on how long the other takes.
    pub agent_message_gate: Option<AgentMessageGate>,
    /// A gate the next `ask` waits at before it files the request, as a slow harness does; that ask takes it, so the
    /// asks after it pass, and one can be filed while the first waits.
    pub ask_gate: Option<AgentMessageGate>,
    /// Every `ask`, `reply` and `talkReply` it was run for, by op and agent, refused or not: what a test reads to
    /// know the runtime was never run.
    pub agent_calls: Vec<(String, String)>,
    /// The teams whose view it never answers, as a harness that hangs: by team id.
    pub views_stalled: Vec<agency_proto::Id>,
    /// Whether every view fails, as with a harness that cannot be run.
    pub views_fail: bool,
    /// What every view is answered with instead, when set: the harness's own word, such as that it has no such team.
    pub refuses_view: Option<RuntimeError>,
    /// When the view says it was made; a day long past when not set.
    pub view_made_at: Option<Timestamp>,
    /// Whether the view with the team's turn alone fails, as with a harness that cannot be run at that moment.
    pub team_turn_fails: bool,
    /// A gate the next `view` waits at before it answers, as a slow harness does; that view takes it.
    pub view_gate: Option<AgentMessageGate>,
    /// A gate `message` waits at for the team named, before it takes the message, as a harness that is slow for one
    /// team does; the other teams' messages pass.
    pub message_gate: Option<(agency_proto::Id, AgentMessageGate)>,
    /// While set, a decision waits here before the runtime looks at it, and a new ticket once it is made, before the
    /// runtime answers.
    pub decision_gate: Option<AgentMessageGate>,
    /// While set, `decide` answers it and applies nothing.
    pub refuses_decision: Option<RuntimeError>,
    /// The node's own writes: what the runtime describes itself as, how each write comes to, and what was sent.
    pub node_writes: NodeWrites,
    /// The settings it was handed (`applySettings`), in order. It applies each one, unless `refuses_settings` is set;
    /// whether it is handed them at all is what `node_writes.description` lists.
    pub settings_handed: Vec<agency_proto::team_settings::ApplySettings>,
    /// What `applySettings` answers instead of applying them, when set: the harness's own failure.
    pub refuses_settings: Option<RuntimeError>,
    /// The version it answers that it applied, when set: otherwise the version it was handed.
    pub answers_applied: Option<u64>,
}

/// The two sides of a held `agentMessage` or `ask`: the runtime notifies `entered` once the call is in its hands, and
/// goes on when `release` is notified.
#[derive(Clone, Debug, Default)]
pub struct AgentMessageGate {
    pub entered: Arc<tokio::sync::Notify>,
    pub release: Arc<tokio::sync::Notify>,
}

#[derive(Clone, Default)]
pub struct MemoryRuntime(pub Arc<Mutex<MemoryRuntimeState>>);

fn no_messages() -> RuntimeError {
    RuntimeError {
        status: 404,
        message: "the team runtime takes no messages".into(),
    }
}

fn poisoned() -> RuntimeError {
    RuntimeError {
        status: 503,
        message: "the memory runtime is poisoned".into(),
    }
}

fn question(id: &str, title: &str, to: Option<&String>, at: &Timestamp) -> Request {
    Request {
        id: id.to_owned(),
        kind: RequestKind::Question,
        title: title.to_owned(),
        context: String::new(),
        document: None,
        from: "lead".into(),
        to: to.cloned(),
        created_at: at.clone(),
        issue: None,
        blocks: vec![],
        options: vec![],
        thread: None,
        explanation: None,
        answer_with: AnswerWith {
            kind: EnvelopeKind::Answer,
            target: id.to_owned(),
        },
        waiting: None,
        via: None,
    }
}

/// An answer to a request an agent filed, as the harness takes one: it goes into the thread and the turn becomes the
/// team's. The request stays open, a comment (text and no choice on a request with options) and a choice alike;
/// closing it is the team's. `false` when the decision is no answer to such a request.
fn answered_asked(state: &mut MemoryRuntimeState, decision: &RuntimeDecision) -> bool {
    if decision.kind != EnvelopeKind::Answer {
        return false;
    }
    let Some(request) = state.asked.iter_mut().find(|one| one.id == decision.target) else {
        return false;
    };
    request
        .thread
        .get_or_insert_with(Vec::new)
        .push(ThreadMessage {
            from: decision
                .by_participant
                .clone()
                .unwrap_or_else(|| "owner".into()),
            text: decision.payload.text.clone(),
            choice: decision.payload.choice.clone(),
            by: Some(decision.by.clone()),
            at: memory_time(),
        });
    request.waiting = Some(RequestTurn::Team);
    true
}

/// The time every answer of the memory runtime carries.
fn memory_time() -> Timestamp {
    Timestamp::parse("2026-01-01T00:00:00Z").expect("a valid time")
}

/// The entry of the conversation feed a `talkReply` makes, as a harness puts it there for the node to read back: a
/// `reply` answering the message, or a `held` one with no text. Only for a message this runtime was handed, whose
/// writer it knows; it comes after the feed's last entry.
fn talk_reply_entry(
    state: &MemoryRuntimeState,
    from: &str,
    reply: &AgentTalkReply,
    held: bool,
) -> Option<agency_proto::conversation::ConversationEntry> {
    use agency_proto::conversation::{ConversationEntry, ConversationEntryKind};
    let message = state
        .messages
        .iter()
        .find(|message| message.signed.body.id == reply.in_reply_to)?;
    let at = state
        .conversation
        .last()
        .map_or_else(memory_time, |last| last.at.clone());
    Some(ConversationEntry {
        id: format!("talk-reply-{}", state.conversation.len() + 1),
        at,
        kind: if held {
            ConversationEntryKind::Held
        } else {
            ConversationEntryKind::Reply
        },
        member: message.by.clone(),
        participant: from.to_owned(),
        message: None,
        in_reply_to: vec![reply.in_reply_to.clone()],
        text: (!held).then(|| reply.text.clone()),
        refused_because: None,
    })
}

/// Whether the agent ops are taken: a runtime that lists none answers 404, and a set refusal is answered instead.
fn agent_op_allowed(state: &MemoryRuntimeState, op: &str) -> Result<(), RuntimeError> {
    if state.takes_no_agent_ops {
        return Err(agency_core::ports::not_offered(op));
    }
    match &state.refuses_agent_op {
        Some(refusal) => Err(refusal.clone()),
        None => Ok(()),
    }
}

/// The request `ask` files, as the view shows it: for the team's owner when `to` is absent or `owner`.
fn asked_request(id: &str, from: &str, ask: Ask) -> Request {
    let explanation = ask.explanation().ok().flatten();
    let options = ask
        .options
        .into_iter()
        .map(|one| RequestOption {
            key: one.key,
            text: one.text,
            is_recommended: one.is_recommended,
            detail: one.detail,
        })
        .collect();
    Request {
        id: id.to_owned(),
        kind: match ask.kind {
            AskKind::Question => RequestKind::Question,
            AskKind::Proposal => RequestKind::Proposal,
        },
        title: ask.title,
        context: ask.context,
        document: ask.document,
        from: from.to_owned(),
        to: ask.to.filter(|to| to != "owner"),
        created_at: memory_time(),
        issue: ask.issue,
        blocks: ask.blocks,
        options,
        thread: None,
        explanation,
        answer_with: AnswerWith {
            kind: EnvelopeKind::Answer,
            target: id.to_owned(),
        },
        waiting: Some(RequestTurn::Owner),
        via: None,
    }
}

fn pending_decision(item: &str, title: &str, to: Option<&String>, at: &Timestamp) -> Request {
    Request {
        id: format!("d-{item}"),
        kind: RequestKind::PendingDecision,
        explanation: None,
        answer_with: AnswerWith {
            kind: EnvelopeKind::Judge,
            target: item.to_owned(),
        },
        ..question(item, title, to, at)
    }
}

impl MemoryRuntime {
    /// The view, with the requests whose turn is the team's only when `with_team_turn`, as a harness lists them.
    /// Never done for a team in `views_stalled`.
    async fn stall_if_asked(&self, team: &HostedTeam) {
        let is_stalled = self
            .0
            .lock()
            .is_ok_and(|state| state.views_stalled.contains(&team.team));
        if is_stalled {
            std::future::pending::<()>().await;
        }
    }

    fn team_view(&self, team: &HostedTeam, with_team_turn: bool) -> Result<TeamView, RuntimeError> {
        let state = self.0.lock().map_err(|_| poisoned())?;
        if state.views_fail {
            return Err(RuntimeError {
                status: 503,
                message: "no view".into(),
            });
        }
        if let Some(refusal) = &state.refuses_view {
            return Err(refusal.clone());
        }
        let at = Timestamp::parse("2026-01-01T00:00:00Z").map_err(|error| RuntimeError {
            status: 503,
            message: error.to_string(),
        })?;
        let questions = state
            .requests
            .iter()
            .map(|(id, title)| question(id, title, state.to.get(id), &at));
        let pending = state
            .pending
            .iter()
            .map(|(item, title)| pending_decision(item, title, state.to.get(item), &at));
        let asked = state
            .asked
            .iter()
            .filter(|one| with_team_turn || one.waits_for_addressee())
            .cloned();
        let requests = questions.chain(pending).chain(asked).collect();
        Ok(TeamView {
            org: team.org.clone(),
            team: team.team.clone(),
            label: state.label.clone().unwrap_or_else(|| team.team.to_string()),
            generated_at: state.view_made_at.clone().unwrap_or(at),
            people: state.people.clone(),
            requests,
            work: vec![],
            epics: state.epics.clone(),
            needs_members: None,
        })
    }
}

#[async_trait]
impl TeamRuntime for MemoryRuntime {
    fn offer_definition(&self, _definition: std::sync::Arc<agency_proto::org::SignedOrg>) {}

    fn offer_figures(
        &self,
        _team: &HostedTeam,
        _as_of: String,
        _figures: Vec<agency_proto::figures::KpiFigure>,
    ) {
    }

    fn offer_needs_below(&self, _team: &HostedTeam, _below: Vec<agency_proto::needs::NeedsBelow>) {}

    async fn takes_needs_below(&self, _team: &HostedTeam) -> bool {
        true
    }

    fn offer_tickets_elsewhere(
        &self,
        _team: &HostedTeam,
        _elsewhere: agency_proto::elsewhere::HandedElsewhere,
    ) {
    }

    /// It keeps nothing of what it is offered, so it makes no read of the other teams for it.
    async fn takes_tickets_elsewhere(&self, _team: &HostedTeam) -> bool {
        false
    }

    async fn view(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        self.stall_if_asked(team).await;
        let gate = self.0.lock().map_err(|_| poisoned())?.view_gate.take();
        if let Some(gate) = gate {
            gate.entered.notify_one();
            gate.release.notified().await;
        }
        self.team_view(team, false)
    }

    async fn view_with_team_turn(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        self.stall_if_asked(team).await;
        if self.0.lock().map_err(|_| poisoned())?.team_turn_fails {
            return Err(RuntimeError {
                status: 503,
                message: "no view".into(),
            });
        }
        self.team_view(team, true)
    }

    async fn members(
        &self,
        team: &HostedTeam,
    ) -> Result<agency_proto::runtime_members::RuntimeMembers, RuntimeError> {
        let state = self.0.lock().map_err(|_| poisoned())?;
        state.members.get(&team.team).cloned().unwrap_or_else(|| {
            Err(RuntimeError {
                status: 404,
                message: "the team runtime does not report its members".into(),
            })
        })
    }

    async fn prioritize(
        &self,
        _team: &HostedTeam,
        target: &str,
        priority: PriorityChoice,
        by: &Id,
        _by_participant: Option<&str>,
    ) -> Result<(), RuntimeError> {
        let mut state = self.0.lock().map_err(|_| poisoned())?;
        if state.unprioritizable {
            return Err(RuntimeError {
                status: 404,
                message: "the team runtime does not take priorities".into(),
            });
        }
        state
            .prioritized
            .push((target.to_owned(), priority, by.clone()));
        Ok(())
    }

    async fn move_ticket(
        &self,
        _team: &HostedTeam,
        from: &str,
        target: &str,
        status: agency_proto::view::WorkStatus,
    ) -> Result<(), RuntimeError> {
        let mut state = self.0.lock().map_err(|_| poisoned())?;
        if state.tickets.is_none() {
            return Err(agency_core::ports::not_offered(
                agency_proto::agent_tools::MOVE_TICKET_OP,
            ));
        }
        state
            .moved
            .push((target.to_owned(), status, from.to_owned()));
        Ok(())
    }

    async fn change_task(
        &self,
        _team: &HostedTeam,
        change: agency_proto::ticket_change::TaskChange,
    ) -> Result<(), RuntimeError> {
        let mut state = self.0.lock().map_err(|_| poisoned())?;
        let Some(Ok(tickets)) = state.tickets.as_ref() else {
            return Err(agency_core::ports::not_offered(change.op()));
        };
        if state.changed.iter().any(|done| done.id() == change.id()) {
            return Ok(());
        }
        let after = super::task_changes::apply(tickets, &change)?;
        state.tickets = Some(Ok(after));
        state.changed.push(change);
        if state.change_answers_lost > 0 {
            state.change_answers_lost -= 1;
            return Err(RuntimeError {
                status: 503,
                message: "the answer was lost".into(),
            });
        }
        Ok(())
    }

    async fn create_ticket(
        &self,
        _team: &HostedTeam,
        ticket: agency_proto::create_ticket::NewTicket,
    ) -> Result<agency_proto::create_ticket::TicketCreated, RuntimeError> {
        let (made, gate) = {
            let mut state = self.0.lock().map_err(|_| poisoned())?;
            (make_ticket(&mut state, ticket), state.decision_gate.clone())
        };
        if let Some(gate) = gate {
            gate.entered.notify_one();
            gate.release.notified().await;
        }
        made
    }

    async fn ask(&self, _team: &HostedTeam, from: &str, ask: Ask) -> Result<Asked, RuntimeError> {
        let gate = self.0.lock().map_err(|_| poisoned())?.ask_gate.take();
        if let Some(gate) = gate {
            gate.entered.notify_one();
            gate.release.notified().await;
        }
        let mut state = self.0.lock().map_err(|_| poisoned())?;
        state.agent_calls.push((ASK_OP.into(), from.into()));
        agent_op_allowed(&state, ASK_OP)?;
        let id = format!("a-{}", state.asked.len() + 1);
        let request = asked_request(&id, from, ask);
        state.asked.push(request);
        Ok(Asked { id })
    }

    async fn reply(
        &self,
        _team: &HostedTeam,
        from: &str,
        reply: AgentReply,
    ) -> Result<(), RuntimeError> {
        let mut state = self.0.lock().map_err(|_| poisoned())?;
        state.agent_calls.push((REPLY_OP.into(), from.into()));
        agent_op_allowed(&state, REPLY_OP)?;
        let request = state
            .asked
            .iter_mut()
            .find(|one| one.id == reply.request)
            .ok_or_else(|| RuntimeError {
                status: 404,
                message: format!("no request {}", reply.request),
            })?;
        if request.from != from {
            return Err(RuntimeError {
                status: 403,
                message: "not the participant's request".into(),
            });
        }
        request
            .thread
            .get_or_insert_with(Vec::new)
            .push(ThreadMessage {
                from: from.to_owned(),
                text: reply.text,
                choice: None,
                by: None,
                at: memory_time(),
            });
        // The author's reply gives the turn back to the addressee, as `scrum request reply` does.
        request.waiting = Some(RequestTurn::Owner);
        Ok(())
    }

    /// Closes an agent's own answered request, as `scrum request close` does: 404 for none, 403 for another's, 409
    /// while it waits for its addressee. A closed request leaves the view in both turns.
    async fn close(
        &self,
        _team: &HostedTeam,
        from: &str,
        close: AgentClose,
    ) -> Result<(), RuntimeError> {
        let mut state = self.0.lock().map_err(|_| poisoned())?;
        state.agent_calls.push((CLOSE_OP.into(), from.into()));
        agent_op_allowed(&state, CLOSE_OP)?;
        let at = state
            .asked
            .iter()
            .position(|one| one.id == close.request)
            .ok_or_else(|| RuntimeError {
                status: 404,
                message: format!("no request {}", close.request),
            })?;
        let request = &state.asked[at];
        if request.from != from {
            return Err(RuntimeError {
                status: 403,
                message: "not the participant's request".into(),
            });
        }
        if request.waits_for_addressee() {
            return Err(RuntimeError {
                status: 409,
                message: "it still waits for an answer".into(),
            });
        }
        state.asked.remove(at);
        Ok(())
    }

    async fn described(&self, _team: &HostedTeam) -> Result<Describe, RuntimeError> {
        self.0
            .lock()
            .map_err(|_| poisoned())?
            .node_writes
            .described(false)
    }

    async fn described_now(&self, _team: &HostedTeam) -> Result<Describe, RuntimeError> {
        self.0
            .lock()
            .map_err(|_| poisoned())?
            .node_writes
            .described(true)
    }

    async fn node_ask(
        &self,
        _team: &HostedTeam,
        from: &str,
        ask: Ask,
        write_id: Option<WriteId>,
    ) -> Result<Asked, NodeWriteError> {
        let call = NodeWriteCall {
            from: from.to_owned(),
            write_id,
            sent: NodeWriteSent::Ask(ask),
        };
        let mut state = self
            .0
            .lock()
            .map_err(|_| NodeWriteError::NotRun(poisoned()))?;
        state.node_writes.run(call).map(|id| Asked { id })
    }

    async fn node_close(
        &self,
        _team: &HostedTeam,
        from: &str,
        close: AgentClose,
        write_id: Option<WriteId>,
    ) -> Result<(), NodeWriteError> {
        let call = NodeWriteCall {
            from: from.to_owned(),
            write_id,
            sent: NodeWriteSent::Close(close),
        };
        let mut state = self
            .0
            .lock()
            .map_err(|_| NodeWriteError::NotRun(poisoned()))?;
        state.node_writes.run(call).map(|_| ())
    }

    async fn talk_reply(
        &self,
        _team: &HostedTeam,
        from: &str,
        reply: AgentTalkReply,
    ) -> Result<TalkReplied, RuntimeError> {
        let mut state = self.0.lock().map_err(|_| poisoned())?;
        state.agent_calls.push((TALK_REPLY_OP.into(), from.into()));
        agent_op_allowed(&state, TALK_REPLY_OP)?;
        let held = state.holds_talk_replies;
        if let Some(entry) = talk_reply_entry(&state, from, &reply, held) {
            state.conversation.push(entry);
        }
        state
            .talk_replies
            .push((reply.in_reply_to, from.to_owned(), reply.text));
        Ok(TalkReplied { held })
    }

    async fn agent_message(
        &self,
        _team: &HostedTeam,
        message: agency_proto::agent_message::RuntimeMessageFromAgent,
    ) -> Result<(), RuntimeError> {
        let gate = self
            .0
            .lock()
            .map_err(|_| poisoned())?
            .agent_message_gate
            .clone();
        if let Some(gate) = gate {
            gate.entered.notify_one();
            gate.release.notified().await;
        }
        let mut state = self.0.lock().map_err(|_| poisoned())?;
        agent_op_allowed(&state, agency_proto::agent_message::AGENT_MESSAGE_OP)?;
        state.agent_messages.push(message);
        Ok(())
    }

    async fn message(
        &self,
        team: &HostedTeam,
        message: agency_proto::conversation::RuntimeMessage,
    ) -> Result<(), RuntimeError> {
        let gate = self.0.lock().map_err(|_| poisoned())?.message_gate.clone();
        if let Some((_, gate)) = gate.filter(|(gated, _)| *gated == team.team) {
            gate.entered.notify_one();
            gate.release.notified().await;
        }
        let delay = self.0.lock().map_err(|_| poisoned())?.message_delay;
        if let Some(delay) = delay {
            tokio::time::sleep(delay).await;
        }
        let mut state = self.0.lock().map_err(|_| poisoned())?;
        if state.takes_no_messages {
            return Err(no_messages());
        }
        if let Some(refusal) = state.refuses_message.clone() {
            return Err(refusal);
        }
        state.messages.push(message);
        Ok(())
    }

    async fn conversation(
        &self,
        team: &HostedTeam,
        after: Option<String>,
        limit: u32,
        _wait_seconds: u32,
    ) -> Result<agency_proto::conversation::ConversationFeed, RuntimeError> {
        let state = self.0.lock().map_err(|_| poisoned())?;
        if state.takes_no_messages {
            return Err(no_messages());
        }
        let start = after
            .and_then(|cursor| cursor.parse::<usize>().ok())
            .unwrap_or(0);
        let entries: Vec<_> = state
            .conversation
            .iter()
            .skip(start)
            .take(limit as usize)
            .cloned()
            .collect();
        let next = start + entries.len();
        Ok(agency_proto::conversation::ConversationFeed {
            org: team.org.clone(),
            team: team.team.clone(),
            truncated: next < state.conversation.len(),
            entries,
            cursor: next.to_string(),
        })
    }

    async fn decide(
        &self,
        _team: &HostedTeam,
        decision: RuntimeDecision,
    ) -> Result<(), RuntimeError> {
        let gate = self.0.lock().map_err(|_| poisoned())?.decision_gate.clone();
        if let Some(gate) = gate {
            gate.entered.notify_one();
            gate.release.notified().await;
        }
        let mut state = self.0.lock().map_err(|_| poisoned())?;
        if let Some(refusal) = state.refuses_decision.clone() {
            return Err(refusal);
        }
        if answered_asked(&mut state, &decision) {
            state.applied.push(decision);
            return Ok(());
        }
        let moves_turn = state.moves_turn_on_decide;
        let waiting = match decision.kind {
            EnvelopeKind::Answer => &mut state.requests,
            EnvelopeKind::Judge => &mut state.pending,
            EnvelopeKind::Prioritize
            | EnvelopeKind::CreateTicket
            | EnvelopeKind::SetStatus
            | EnvelopeKind::Assign => {
                return Err(RuntimeError {
                    status: 400,
                    message: "only an answer or a judgement is a decision of `decide`".into(),
                })
            }
        };
        let Some(position) = waiting.iter().position(|(id, _)| id == &decision.target) else {
            return Err(RuntimeError {
                status: 404,
                message: format!("no such request: {}", decision.target),
            });
        };
        // With `moves_turn_on_decide`, an answered request no longer waits for its decider: a second decision on it finds nothing
        // waiting (the node's addressee check is the guard; this runtime would take a second answer).
        if moves_turn {
            waiting.remove(position);
        }
        state.applied.push(decision);
        if state.decide_answers_lost > 0 {
            state.decide_answers_lost -= 1;
            return Err(RuntimeError {
                status: 503,
                message: format!("{} 20 seconds", RuntimeError::STALL_PREFIX),
            });
        }
        Ok(())
    }

    async fn token_usage(&self, _team: &HostedTeam, days: u32) -> Result<TokenUsage, RuntimeError> {
        let mut state = self.0.lock().map_err(|_| poisoned())?;
        state.usage_days.push(days);
        let usage = state
            .usage
            .clone()
            .map(|usage| TokenUsage { days, ..usage });
        usage.ok_or_else(|| RuntimeError {
            status: 404,
            message: "the memory runtime does not report token usage".into(),
        })
    }

    async fn participant_metrics(
        &self,
        _team: &HostedTeam,
        days: u32,
        utc_offset_minutes: i32,
    ) -> Result<agency_proto::participant_metrics::ParticipantMetrics, RuntimeError> {
        let mut state = self.0.lock().map_err(|_| poisoned())?;
        state.participant_asks.push((days, utc_offset_minutes));
        let metrics = state.participants.clone().map(|metrics| {
            agency_proto::participant_metrics::ParticipantMetrics { days, ..metrics }
        });
        metrics.ok_or_else(|| RuntimeError {
            status: 404,
            message: "the memory runtime does not report participant metrics".into(),
        })
    }

    async fn apply_settings(
        &self,
        _team: &HostedTeam,
        settings: agency_proto::team_settings::ApplySettings,
    ) -> Result<agency_proto::team_settings::SettingsApplied, RuntimeError> {
        let mut state = self.0.lock().map_err(|_| poisoned())?;
        let applied = state.answers_applied.unwrap_or(settings.version());
        state.settings_handed.push(settings);
        match &state.refuses_settings {
            Some(error) => Err(error.clone()),
            None => Ok(agency_proto::team_settings::SettingsApplied { applied }),
        }
    }

    async fn talk_setup(
        &self,
        _team: &HostedTeam,
    ) -> Result<agency_core::talk_check::TalkSetup, RuntimeError> {
        let state = self.0.lock().map_err(|_| poisoned())?;
        Ok(agency_core::talk_check::TalkSetup {
            takes_messages: !state.takes_no_messages,
            report: state.talk_settings.clone(),
        })
    }

    async fn tickets(
        &self,
        team: &HostedTeam,
    ) -> Result<agency_proto::tickets::Tickets, RuntimeError> {
        let state = self.0.lock().map_err(|_| poisoned())?;
        let answer = state.tickets.clone().ok_or_else(|| RuntimeError {
            status: 404,
            message: "the memory runtime does not report tickets".into(),
        })?;
        answer.map(|tickets| agency_proto::tickets::Tickets {
            org: team.org.clone(),
            team: team.team.clone(),
            ..tickets
        })
    }

    async fn activity(
        &self,
        team: &HostedTeam,
        since: &Timestamp,
        limit: u32,
    ) -> Result<Activity, RuntimeError> {
        let mut state = self.0.lock().map_err(|_| poisoned())?;
        state.activity_asked.push((since.clone(), limit));
        let Some(all) = state.activity.as_ref() else {
            return Err(RuntimeError {
                status: 404,
                message: "the memory runtime does not report activity".into(),
            });
        };
        let after: Vec<&ActivityEvent> = all
            .iter()
            .filter(|event| clock::parse(event.at.as_str()) > clock::parse(since.as_str()))
            .collect();
        let limit = limit as usize;
        let truncated = after.len() > limit;
        let events: Vec<ActivityEvent> = after.into_iter().take(limit).cloned().collect();
        let generated_at = events
            .last()
            .map_or_else(|| since.clone(), |last| last.at.clone());
        Ok(Activity {
            org: team.org.clone(),
            team: team.team.clone(),
            generated_at,
            truncated,
            events,
        })
    }
}

/// Makes the ticket, or gives the one it made for the same envelope.
fn make_ticket(
    state: &mut MemoryRuntimeState,
    ticket: agency_proto::create_ticket::NewTicket,
) -> Result<agency_proto::create_ticket::TicketCreated, RuntimeError> {
    if state.cannot_create {
        return Err(RuntimeError {
            status: 404,
            message: "the team runtime does not take new tickets".into(),
        });
    }
    let reference = match state.created.iter().find(|(made, _)| made.id == ticket.id) {
        Some((_, reference)) => reference.clone(),
        None => {
            let reference = format!("app#{}", 100 + state.created.len());
            state.created.push((ticket, reference.clone()));
            reference
        }
    };
    if state.create_answers_lost > 0 {
        state.create_answers_lost -= 1;
        return Err(RuntimeError {
            status: 503,
            message: "the answer was lost".into(),
        });
    }
    Ok(agency_proto::create_ticket::TicketCreated { reference })
}
