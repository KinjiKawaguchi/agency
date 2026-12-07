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

    /// What the team's runtime says of itself in `describe`, as the node keeps it (described again when it is old, or
    /// lacks what the node's own writes want: `ask` and `close`). A runtime that cannot be described answers its failure.
    async fn described(&self, _team: &HostedTeam) -> Result<Describe, RuntimeError> {
        Err(not_offered("describe"))
    }

    /// The team's runtime described now, never from what the node keeps: what a call that sends a `writeId` again is
    /// decided by (agency#3449), since a runtime that stopped listing `writeId` since may file the write again. A describe
    /// that fails answers its failure, never the kept description.
    async fn described_now(&self, _team: &HostedTeam) -> Result<Describe, RuntimeError> {
        Err(not_offered("describe"))
    }

    /// The node's own request, filed from `from` (agency#3449): one run of the command, under `write_id` as given, with
    /// no look at the view and no second run; the caller keeps the attempt and decides any next call. `write_id` is
    /// `Some` only for a runtime whose `describe` lists `writeId`: a runtime that does not list `ask`, or no longer lists
    /// `writeId` for a call that sends one, is not run (`NotListed`).
    async fn node_ask(
        &self,
        _team: &HostedTeam,
        _from: &str,
        _ask: Ask,
        _write_id: Option<WriteId>,
    ) -> Result<Asked, NodeWriteError> {
        Err(NodeWriteError::NotListed(not_offered(
            agency_proto::agent_tools::ASK_OP,
        )))
    }

    /// The node's own close of a request it filed, as `node_ask` writes: one run, `write_id` as given.
    async fn node_close(
        &self,
        _team: &HostedTeam,
        _from: &str,
        _close: AgentClose,
        _write_id: Option<WriteId>,
    ) -> Result<(), NodeWriteError> {
        Err(NodeWriteError::NotListed(not_offered(
            agency_proto::agent_tools::CLOSE_OP,
        )))
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RuntimeCommand;
    use futures_util::FutureExt;

    /// A runtime that implements only what every runtime must: the node's own writes are its defaults.
    struct Bare;

    #[async_trait]
    impl TeamRuntime for Bare {
        async fn view(&self, _: &HostedTeam) -> Result<TeamView, RuntimeError> {
            Err(not_offered("view"))
        }
        async fn decide(&self, _: &HostedTeam, _: RuntimeDecision) -> Result<(), RuntimeError> {
            Err(not_offered("decide"))
        }
        async fn token_usage(&self, _: &HostedTeam, _: u32) -> Result<TokenUsage, RuntimeError> {
            Err(not_offered("tokenUsage"))
        }
        async fn activity(
            &self,
            _: &HostedTeam,
            _: &Timestamp,
            _: u32,
        ) -> Result<Activity, RuntimeError> {
            Err(not_offered("activity"))
        }
        async fn talk_setup(
            &self,
            _: &HostedTeam,
        ) -> Result<crate::talk_check::TalkSetup, RuntimeError> {
            Err(not_offered("talkSetup"))
        }
    }

    #[test]
    fn a_runtime_that_does_not_implement_the_nodes_writes_runs_none_of_them() {
        let id = |text: &str| Id::parse(text).expect("an id");
        let team = HostedTeam::new(
            id("acme"),
            id("app"),
            id("alice"),
            RuntimeCommand::of(vec![]),
        );
        let ask = serde_json::from_value(
            serde_json::json!({ "kind": "question", "title": "t", "context": "c" }),
        )
        .expect("an ask");
        let close = AgentClose {
            request: "r-1".into(),
            note: None,
        };
        let not_listed = |op: &str| NodeWriteError::NotListed(not_offered(op));
        let asked = Bare.node_ask(&team, "rules", ask, None).now_or_never();
        assert_eq!(
            asked,
            Some(Err(not_listed(agency_proto::agent_tools::ASK_OP)))
        );
        let closed = Bare.node_close(&team, "rules", close, None).now_or_never();
        assert_eq!(
            closed,
            Some(Err(not_listed(agency_proto::agent_tools::CLOSE_OP)))
        );
        for described in [
            Bare.described(&team).now_or_never(),
            Bare.described_now(&team).now_or_never(),
        ] {
            assert_eq!(
                described.map(|one| one.map_err(|error| error.status)),
                Some(Err(404))
            );
        }
    }
}
