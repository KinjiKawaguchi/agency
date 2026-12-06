//! A team runtime (agency-runtime/1): what a team on this node answers for its view, its decisions, its numbers, its tickets and its conversations.
use crate::config::HostedTeam;
use crate::error::Result;
use agency_proto::activity::Activity;
use agency_proto::agent_tools::{AgentClose, AgentReply, AgentTalkReply, Ask, Asked, TalkReplied};
use agency_proto::create_ticket::{NewTicket, TicketCreated};
use agency_proto::participant_metrics::ParticipantMetrics;
use agency_proto::prioritize::PriorityChoice;
use agency_proto::runtime::RuntimeError;
use agency_proto::runtime_members::RuntimeMembers;
use agency_proto::tickets::Tickets;
use agency_proto::{Id, RuntimeDecision, TeamView, Timestamp, TokenUsage};
use async_trait::async_trait;

/// The runtimes of the teams this node hosts (agency-runtime/1).
///
/// The decorator that times these calls (`TimedRuntime` in `agency-adapters`) must forward every method,
/// those with a default body too, or the node would run the default instead of the adapter.
#[async_trait]
pub trait TeamRuntime: Send + Sync {
    /// The org's definition this node holds now (the root's latest version), offered before a read of a team, for
    /// the runtime to be handed with its next `view` (agency#2834). A runtime that takes none ignores it.
    fn offer_definition(&self, _definition: std::sync::Arc<agency_proto::org::SignedOrg>) {}
    /// The team's view as its people read it: the open requests whose turn is the addressee's only.
    async fn view(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError>;
    /// The team's view with the open requests in both turns (`Request::waiting`), for an agent's own tools only. A
    /// runtime that lists one turn answers what `view` answers.
    async fn view_with_team_turn(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        self.view(team).await
    }
    async fn decide(
        &self,
        team: &HostedTeam,
        decision: RuntimeDecision,
    ) -> Result<(), RuntimeError>;
    /// The team's token usage over the last `days` days. A runtime that does not report usage
    /// answers 404.
    async fn token_usage(&self, team: &HostedTeam, days: u32) -> Result<TokenUsage, RuntimeError>;
    /// The team's participants over the last `days` days, with the days cut at `utc_offset_minutes` (minutes
    /// east of UTC). A runtime that does not report them answers 404, which is what a runtime that does not
    /// implement this answers.
    async fn participant_metrics(
        &self,
        _team: &HostedTeam,
        _days: u32,
        _utc_offset_minutes: i32,
    ) -> Result<ParticipantMetrics, RuntimeError> {
        Err(RuntimeError {
            status: 404,
            message: "the team runtime does not report participant metrics".into(),
        })
    }

    /// The team's members, each with whether its session runs, the funding source it runs on and its standby: what the
    /// funding forecast counts its sessions from. A runtime that does not report them answers 404.
    async fn members(&self, _team: &HostedTeam) -> Result<RuntimeMembers, RuntimeError> {
        Err(RuntimeError {
            status: 404,
            message: "the team runtime does not report its members".into(),
        })
    }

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
    /// The team's tickets: the epics it answers for with every child, and its tickets in no epic, checked
    /// and printable. A runtime that does not report them answers 404, which is what a runtime that does not
    /// implement this answers.
    async fn tickets(&self, _team: &HostedTeam) -> Result<Tickets, RuntimeError> {
        Err(RuntimeError {
            status: 404,
            message: "the team runtime does not report tickets".into(),
        })
    }

    /// Sets the board's Priority of the ticket `target` names to `priority`, or clears it, as `by` (the org
    /// member who decided; `by_participant` is their name in the team's runtime). A runtime that cannot take a
    /// priority answers 404, which is what a runtime that does not implement this answers.
    async fn prioritize(
        &self,
        _team: &HostedTeam,
        _target: &str,
        _priority: PriorityChoice,
        _by: &Id,
        _by_participant: Option<&str>,
    ) -> Result<(), RuntimeError> {
        Err(RuntimeError {
            status: 404,
            message: "the team runtime does not take priorities".into(),
        })
    }

    /// Makes one ticket on the team's board, as `ticket.by` (the team's owner), and gives its item reference. The
    /// runtime makes at most one ticket for `ticket.id`: a call again with the same id gives the same reference
    /// and makes nothing. A runtime that does not take new tickets answers 404, which is what a runtime that does
    /// not implement this answers.
    async fn create_ticket(
        &self,
        _team: &HostedTeam,
        _ticket: NewTicket,
    ) -> Result<TicketCreated, RuntimeError> {
        Err(RuntimeError {
            status: 404,
            message: "the team runtime does not take new tickets".into(),
        })
    }

    /// Hands a message the node has checked to the team's runtime, which stores it and puts it into the agent's
    /// session before it expires (`{}` never means it was read). A runtime that takes no messages (it does not list
    /// both `message` and `conversation`) answers 404, which is what a runtime that does not implement this answers.
    async fn message(
        &self,
        _team: &HostedTeam,
        _message: agency_proto::conversation::RuntimeMessage,
    ) -> Result<(), RuntimeError> {
        Err(RuntimeError {
            status: 404,
            message: "the team runtime takes no messages".into(),
        })
    }

    /// What became of the messages, and the agents' replies, after the cursor `after`, checked
    /// (`ConversationFeed::check`): at most `limit` entries, the runtime holding its answer up to `wait_seconds`
    /// for one. A runtime that takes no messages answers 404.
    async fn conversation(
        &self,
        _team: &HostedTeam,
        _after: Option<String>,
        _limit: u32,
        _wait_seconds: u32,
    ) -> Result<agency_proto::conversation::ConversationFeed, RuntimeError> {
        Err(RuntimeError {
            status: 404,
            message: "the team runtime takes no messages".into(),
        })
    }

    /// Files a request from the participant `from`, as the harness's own command does (agency#1167). A runtime that
    /// does not list `ask` answers 404, which is what a runtime that does not implement this answers.
    async fn ask(&self, _team: &HostedTeam, _from: &str, _ask: Ask) -> Result<Asked, RuntimeError> {
        Err(not_offered(agency_proto::agent_tools::ASK_OP))
    }

    /// A reply from `from` in the thread of its own request. A runtime that does not list `reply` answers 404.
    async fn reply(
        &self,
        _team: &HostedTeam,
        _from: &str,
        _reply: AgentReply,
    ) -> Result<(), RuntimeError> {
        Err(not_offered(agency_proto::agent_tools::REPLY_OP))
    }

    /// `from` closes its own answered request. A runtime that does not list `close` answers 404.
    async fn close(
        &self,
        _team: &HostedTeam,
        _from: &str,
        _close: AgentClose,
    ) -> Result<(), RuntimeError> {
        Err(not_offered(agency_proto::agent_tools::CLOSE_OP))
    }

    /// Hands an agent message the node has checked to the team's runtime, which stores it and puts it into the
    /// addressee's session before it expires, or drops it (agency#1373). A runtime that does not list `agentMessage`
    /// answers 404.
    async fn agent_message(
        &self,
        _team: &HostedTeam,
        _message: agency_proto::agent_message::RuntimeMessageFromAgent,
    ) -> Result<(), RuntimeError> {
        Err(not_offered(agency_proto::agent_message::AGENT_MESSAGE_OP))
    }

    /// `from`'s answer to a message the node handed to it. A runtime that does not list `talkReply` answers 404.
    async fn talk_reply(
        &self,
        _team: &HostedTeam,
        _from: &str,
        _reply: AgentTalkReply,
    ) -> Result<TalkReplied, RuntimeError> {
        Err(not_offered(agency_proto::agent_tools::TALK_REPLY_OP))
    }
}

/// The 404 of an optional op the runtime does not list: it names the op, and the runtime is not run.
pub fn not_offered(op: &str) -> RuntimeError {
    RuntimeError {
        status: 404,
        message: format!("this team's harness does not take {op} yet"),
    }
}
