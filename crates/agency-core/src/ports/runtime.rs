//! A team runtime (agency-runtime/1): what a team on this node answers for its view, its decisions, its numbers, its tickets and its conversations.
use crate::config::HostedTeam;
use crate::error::Result;
use agency_proto::activity::Activity;
use agency_proto::agent_tools::{AgentClose, AgentReply, AgentTalkReply, Ask, Asked, TalkReplied};
use agency_proto::create_ticket::{NewTicket, TicketCreated};
use agency_proto::participant_metrics::ParticipantMetrics;
use agency_proto::prioritize::PriorityChoice;
use agency_proto::runtime::{Describe, RuntimeError, WriteId};
use agency_proto::runtime_members::RuntimeMembers;
use agency_proto::team_settings::{ApplySettings, SettingsApplied};
use agency_proto::ticket_change::TaskChange;
use agency_proto::tickets::Tickets;
use agency_proto::view::WorkStatus;
use agency_proto::{Id, RuntimeDecision, TeamView, Timestamp, TokenUsage};
use async_trait::async_trait;

/// The runtimes of the teams this node hosts (agency-runtime/1).
///
/// No method has a default body, so every runtime and every decorator of one (`TimedRuntime` in `agency-adapters`)
/// names each op: a decorator that does not forward one does not compile, where a default would have answered in
/// place of the runtime it wraps (agency#3540). A runtime that offers only part of the ops implements
/// [`PartialRuntime`](super::PartialRuntime), whose defaults answer as a runtime that does not list the op.
#[async_trait]
pub trait TeamRuntime: Send + Sync {
    /// The org's definition this node holds now (the root's latest version), offered before a read of a team, for
    /// the runtime to be handed with its next `view` (agency#2834). A runtime that takes none ignores it.
    fn offer_definition(&self, definition: std::sync::Arc<agency_proto::org::SignedOrg>);
    /// The latest figure of each KPI the team's plan aims at, as of `as_of`, offered before a read of the team, for the
    /// runtime to be handed with its next `view` when it lists `figures` (`FIGURES_FEATURE`). A runtime that takes none
    /// ignores it. What is offered replaces what was offered for the team.
    fn offer_figures(
        &self,
        team: &HostedTeam,
        as_of: String,
        figures: Vec<agency_proto::figures::KpiFigure>,
    );
    /// What the views of the teams below the team's unit say of members they need, offered before a read of the team, for the
    /// runtime to be handed with its next `view` when it lists `needsMembersBelow` (`NEEDS_BELOW_FEATURE`). A runtime that
    /// takes none ignores it. What is offered replaces what was offered for the team; an empty list offers nothing.
    fn offer_needs_below(&self, team: &HostedTeam, below: Vec<agency_proto::needs::NeedsBelow>);
    /// Whether the team's runtime would be handed the teams below that need members: it lists `needsMembersBelow`. The node reads the
    /// views of the teams below only when it would, so that a runtime that takes none does not make a read of its team wait on them.
    async fn takes_needs_below(&self, team: &HostedTeam) -> bool;
    /// The tickets the live sessions of the org's other teams work on, offered before a read of the team, for the runtime to be
    /// handed with its next `view` when it lists `ticketsElsewhere` (`TICKETS_ELSEWHERE_FEATURE`). A runtime that takes none
    /// ignores it. What is offered replaces what was offered for the team; an empty list offers nothing.
    fn offer_tickets_elsewhere(
        &self,
        team: &HostedTeam,
        elsewhere: agency_proto::elsewhere::HandedElsewhere,
    );
    /// Whether the team's runtime would be handed the tickets worked on elsewhere: it lists `ticketsElsewhere`. The node reads the
    /// views of the other teams for it only when it would, so that a runtime that takes none does not make a read of its team wait.
    async fn takes_tickets_elsewhere(&self, team: &HostedTeam) -> bool;
    /// The team's view as its people read it: the open requests whose turn is the addressee's only.
    async fn view(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError>;
    /// The team's view with the open requests in both turns (`Request::waiting`), for an agent's own tools only. A
    /// runtime that lists one turn answers what `view` answers.
    async fn view_with_team_turn(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError>;
    /// `view_with_team_turn` from a read of the runtime that begins after this call, never from one kept or under way: for
    /// whether the runtime has something already.
    async fn view_anew(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError>;
    async fn decide(
        &self,
        team: &HostedTeam,
        decision: RuntimeDecision,
    ) -> Result<(), RuntimeError>;
    /// The team's token usage over the last `days` days. A runtime that does not report usage
    /// answers 404.
    async fn token_usage(&self, team: &HostedTeam, days: u32) -> Result<TokenUsage, RuntimeError>;
    /// The team's participants over the last `days` days, with the days cut at `utc_offset_minutes` (minutes
    /// east of UTC). A runtime that does not report them answers 404, as a `PartialRuntime` that does not
    /// implement it does.
    async fn participant_metrics(
        &self,
        team: &HostedTeam,
        days: u32,
        utc_offset_minutes: i32,
    ) -> Result<ParticipantMetrics, RuntimeError>;

    /// The team's members, each with whether its session runs, the funding source it runs on and its standby: what the
    /// funding forecast counts its sessions from. A runtime that does not report them answers 404.
    async fn members(&self, team: &HostedTeam) -> Result<RuntimeMembers, RuntimeError>;

    /// At most `limit` events of the team's activity after `since`, oldest first. A runtime that does not
    /// report activity answers 404.
    async fn activity(
        &self,
        team: &HostedTeam,
        since: &Timestamp,
        limit: u32,
    ) -> Result<Activity, RuntimeError>;

    /// What the runtime says of messages to its agents, for `agency talk-check`: whether `describe` lists `message`
    /// and `conversation`, and its `talkSettings` report when it lists that op.
    async fn talk_setup(
        &self,
        team: &HostedTeam,
    ) -> Result<crate::talk_check::TalkSetup, RuntimeError>;
    /// Hands the team's settings, as the definition it holds gives them, to the harness, which brings its own
    /// configuration to them (agency#4218) and answers the version it applied. A runtime that does not list
    /// `applySettings` answers 404 without being run, as a `PartialRuntime` that does not implement it does.
    async fn apply_settings(
        &self,
        team: &HostedTeam,
        settings: ApplySettings,
    ) -> Result<SettingsApplied, RuntimeError>;
    /// The team's tickets: the epics it answers for with every child, and its tickets in no epic, checked
    /// and printable. A runtime that does not report them answers 404, as a `PartialRuntime` that does not
    /// implement it does.
    async fn tickets(&self, team: &HostedTeam) -> Result<Tickets, RuntimeError>;

    /// Sets the board's Priority of the ticket `target` names to `priority`, or clears it, as `by` (the org
    /// member who decided; `by_participant` is their name in the team's runtime). A runtime that cannot take a
    /// priority answers 404, as a `PartialRuntime` that does not implement it does.
    async fn prioritize(
        &self,
        team: &HostedTeam,
        target: &str,
        priority: PriorityChoice,
        by: &Id,
        by_participant: Option<&str>,
    ) -> Result<(), RuntimeError>;

    /// Moves the ticket `target` names (its `moveWith`) to `status` on the board, for the agent `from`, which the node
    /// has checked holds the team's unit by a delegation of it or in a delegation's reach. A runtime that cannot move tickets answers 404, as a `PartialRuntime` that
    /// does not implement it does.
    async fn move_ticket(
        &self,
        team: &HostedTeam,
        from: &str,
        target: &str,
        status: WorkStatus,
    ) -> Result<(), RuntimeError>;

    /// Makes one ticket on the team's board, as `ticket.by` (the team's owner), and gives its item reference. The
    /// runtime makes at most one ticket for `ticket.id`: a call again with the same id gives the same reference
    /// and makes nothing. A runtime that does not take new tickets answers 404, as a `PartialRuntime` that does
    /// not implement it does.
    async fn create_ticket(
        &self,
        team: &HostedTeam,
        ticket: NewTicket,
    ) -> Result<TicketCreated, RuntimeError>;

    /// Sets a task's status or who holds it, as `change.by` (the team's owner), while the board says what
    /// `change.seen` says; a runtime writes nothing for an id it completed already. A runtime that does not take
    /// the change (it does not list `setStatus` or `assign`) answers 404, as a `PartialRuntime` that does not
    /// implement it does.
    async fn change_task(&self, team: &HostedTeam, change: TaskChange) -> Result<(), RuntimeError>;

    /// Hands a message the node has checked to the team's runtime, which stores it and puts it into the agent's
    /// session before it expires (`{}` never means it was read). A runtime that takes no messages (it does not list
    /// both `message` and `conversation`) answers 404, as a `PartialRuntime` that does not implement it does.
    async fn message(
        &self,
        team: &HostedTeam,
        message: agency_proto::conversation::RuntimeMessage,
    ) -> Result<(), RuntimeError>;

    /// What became of the messages, and the agents' replies, after the cursor `after`, checked
    /// (`ConversationFeed::check`): at most `limit` entries, the runtime holding its answer up to `wait_seconds`
    /// for one. A runtime that takes no messages answers 404.
    async fn conversation(
        &self,
        team: &HostedTeam,
        after: Option<String>,
        limit: u32,
        wait_seconds: u32,
    ) -> Result<agency_proto::conversation::ConversationFeed, RuntimeError>;

    /// Files a request from the participant `from`, as the harness's own command does (agency#1167). A runtime that
    /// does not list `ask` answers 404, as a `PartialRuntime` that does not implement it does.
    async fn ask(&self, team: &HostedTeam, from: &str, ask: Ask) -> Result<Asked, RuntimeError>;

    /// A reply from `from` in the thread of its own request. A runtime that does not list `reply` answers 404.
    async fn reply(
        &self,
        team: &HostedTeam,
        from: &str,
        reply: AgentReply,
    ) -> Result<(), RuntimeError>;

    /// `from` closes its own answered request. A runtime that does not list `close` answers 404.
    async fn close(
        &self,
        team: &HostedTeam,
        from: &str,
        close: AgentClose,
    ) -> Result<(), RuntimeError>;

    /// Hands an agent message the node has checked to the team's runtime, which stores it and puts it into the
    /// addressee's session before it expires, or drops it (agency#1373). A runtime that does not list `agentMessage`
    /// answers 404.
    async fn agent_message(
        &self,
        team: &HostedTeam,
        message: agency_proto::agent_message::RuntimeMessageFromAgent,
    ) -> Result<(), RuntimeError>;

    /// `from`'s answer to a message the node handed to it. A runtime that does not list `talkReply` answers 404.
    async fn talk_reply(
        &self,
        team: &HostedTeam,
        from: &str,
        reply: AgentTalkReply,
    ) -> Result<TalkReplied, RuntimeError>;

    /// What the team's runtime says of itself in `describe`, as the node keeps it (described again when it is old, or
    /// lacks what the node's own writes want: `ask` and `close`). A runtime that cannot be described answers its failure.
    async fn described(&self, team: &HostedTeam) -> Result<Describe, RuntimeError>;

    /// The team's runtime described now, never from what the node keeps: what a call that sends a `writeId` again is
    /// decided by (agency#3449), since a runtime that stopped listing `writeId` since may file the write again. A describe
    /// that fails answers its failure, never the kept description.
    async fn described_now(&self, team: &HostedTeam) -> Result<Describe, RuntimeError>;

    /// The node's own request, filed from `from` (agency#3449): one run of the command, under `write_id` as given, with
    /// no look at the view and no second run; the caller keeps the attempt and decides any next call. `write_id` is
    /// `Some` only for a runtime whose `describe` lists `writeId`: a runtime that does not list `ask`, or no longer lists
    /// `writeId` for a call that sends one, is not run (`NotListed`).
    async fn node_ask(
        &self,
        team: &HostedTeam,
        from: &str,
        ask: Ask,
        write_id: Option<WriteId>,
    ) -> Result<Asked, NodeWriteError>;

    /// The node's own close of a request it filed, as `node_ask` writes: one run, `write_id` as given.
    async fn node_close(
        &self,
        team: &HostedTeam,
        from: &str,
        close: AgentClose,
        write_id: Option<WriteId>,
    ) -> Result<(), NodeWriteError>;
}

/// How a write of the node's own failed (agency#3449): what tells whether the runtime may have done it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeWriteError {
    /// The runtime answered with this error. A refusal (400, 403, 404, 409, 429) wrote nothing; a 503 says that it
    /// could not act.
    Answered(RuntimeError),
    /// The node did not run the command (the runtime could not be described, or its command could not be started):
    /// nothing was written.
    NotRun(RuntimeError),
    /// The node did not run the command, since the runtime does not list the op, or no longer lists `writeId` for a
    /// call that sends one (404 and 409, as the node answers them).
    NotListed(RuntimeError),
    /// The command ran, or may have, and gave no answer the node could read: the write may have been done.
    NoAnswer,
}

/// The 404 of an optional op the runtime does not list: it names the op, and the runtime is not run.
pub fn not_offered(op: &str) -> RuntimeError {
    RuntimeError {
        status: 404,
        message: format!("this team's harness does not take {op} yet"),
    }
}
