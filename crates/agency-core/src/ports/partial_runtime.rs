//! A runtime that offers part of the ops of `agency-runtime/1`: the ops it does not implement answer as a runtime that
//! does not list them.
use super::runtime::{not_offered, NodeWriteError, TeamRuntime};
use crate::config::HostedTeam;
use crate::error::Result;
use agency_proto::activity::Activity;
use agency_proto::agent_tools::{AgentClose, AgentReply, AgentTalkReply, Ask, Asked, TalkReplied};
use agency_proto::create_ticket::{NewTicket, TicketCreated};
use agency_proto::participant_metrics::ParticipantMetrics;
use agency_proto::prioritize::PriorityChoice;
use agency_proto::runtime::{Describe, RuntimeError, WriteId};
use agency_proto::runtime_members::RuntimeMembers;
use agency_proto::team_settings::{ApplySettings, SettingsApplied, APPLY_SETTINGS_OP};
use agency_proto::ticket_change::TaskChange;
use agency_proto::tickets::Tickets;
use agency_proto::view::WorkStatus;
use agency_proto::{Id, RuntimeDecision, TeamView, Timestamp, TokenUsage};
use async_trait::async_trait;

/// A team runtime that implements only some of [`TeamRuntime`]'s ops; each op is documented there. An op it does not
/// implement answers what a runtime that does not list it answers (404, or nothing for `offer_definition`).
///
/// The fakes of tests implement it. A runtime the node runs, and a decorator of one, implement [`TeamRuntime`]
/// itself, which has no defaults, so one that misses an op does not compile (agency#3540).
#[async_trait]
pub trait PartialRuntime: Send + Sync {
    fn offer_definition(&self, _definition: std::sync::Arc<agency_proto::org::SignedOrg>) {}
    fn offer_figures(
        &self,
        _team: &HostedTeam,
        _as_of: String,
        _figures: Vec<agency_proto::figures::KpiFigure>,
    ) {
    }
    fn offer_needs_below(&self, _team: &HostedTeam, _below: Vec<agency_proto::needs::NeedsBelow>) {}
    /// A runtime that does not list `needsBelow` makes no read of the teams below for it.
    async fn takes_needs_below(&self, _team: &HostedTeam) -> bool {
        false
    }
    fn offer_tickets_elsewhere(
        &self,
        _team: &HostedTeam,
        _elsewhere: agency_proto::elsewhere::HandedElsewhere,
    ) {
    }
    /// A runtime that keeps nothing of what it is offered makes no read of the other teams for it.
    async fn takes_tickets_elsewhere(&self, _team: &HostedTeam) -> bool {
        false
    }
    async fn view(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError>;
    async fn view_with_team_turn(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        self.view(team).await
    }
    /// A runtime that keeps no view reads it at each call.
    async fn view_anew(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        self.view_with_team_turn(team).await
    }
    async fn decide(
        &self,
        team: &HostedTeam,
        decision: RuntimeDecision,
    ) -> Result<(), RuntimeError>;
    async fn token_usage(&self, team: &HostedTeam, days: u32) -> Result<TokenUsage, RuntimeError>;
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

    async fn members(&self, _team: &HostedTeam) -> Result<RuntimeMembers, RuntimeError> {
        Err(RuntimeError {
            status: 404,
            message: "the team runtime does not report its members".into(),
        })
    }

    async fn activity(
        &self,
        team: &HostedTeam,
        since: &Timestamp,
        limit: u32,
    ) -> Result<Activity, RuntimeError>;

    async fn talk_setup(
        &self,
        team: &HostedTeam,
    ) -> Result<crate::talk_check::TalkSetup, RuntimeError>;
    async fn apply_settings(
        &self,
        _team: &HostedTeam,
        _settings: ApplySettings,
    ) -> Result<SettingsApplied, RuntimeError> {
        Err(not_offered(APPLY_SETTINGS_OP))
    }

    async fn tickets(&self, _team: &HostedTeam) -> Result<Tickets, RuntimeError> {
        Err(RuntimeError {
            status: 404,
            message: "the team runtime does not report tickets".into(),
        })
    }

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

    async fn change_task(
        &self,
        _team: &HostedTeam,
        change: TaskChange,
    ) -> Result<(), RuntimeError> {
        Err(crate::ports::not_offered(change.op()))
    }

    async fn move_ticket(
        &self,
        _team: &HostedTeam,
        _from: &str,
        _target: &str,
        _status: WorkStatus,
    ) -> Result<(), RuntimeError> {
        Err(not_offered(agency_proto::agent_tools::MOVE_TICKET_OP))
    }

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

    async fn ask(&self, _team: &HostedTeam, _from: &str, _ask: Ask) -> Result<Asked, RuntimeError> {
        Err(not_offered(agency_proto::agent_tools::ASK_OP))
    }

    async fn reply(
        &self,
        _team: &HostedTeam,
        _from: &str,
        _reply: AgentReply,
    ) -> Result<(), RuntimeError> {
        Err(not_offered(agency_proto::agent_tools::REPLY_OP))
    }

    async fn close(
        &self,
        _team: &HostedTeam,
        _from: &str,
        _close: AgentClose,
    ) -> Result<(), RuntimeError> {
        Err(not_offered(agency_proto::agent_tools::CLOSE_OP))
    }

    async fn agent_message(
        &self,
        _team: &HostedTeam,
        _message: agency_proto::agent_message::RuntimeMessageFromAgent,
    ) -> Result<(), RuntimeError> {
        Err(not_offered(agency_proto::agent_message::AGENT_MESSAGE_OP))
    }

    async fn talk_reply(
        &self,
        _team: &HostedTeam,
        _from: &str,
        _reply: AgentTalkReply,
    ) -> Result<TalkReplied, RuntimeError> {
        Err(not_offered(agency_proto::agent_tools::TALK_REPLY_OP))
    }

    async fn described(&self, _team: &HostedTeam) -> Result<Describe, RuntimeError> {
        Err(not_offered("describe"))
    }

    async fn described_now(&self, _team: &HostedTeam) -> Result<Describe, RuntimeError> {
        Err(not_offered("describe"))
    }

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

/// Every op of a [`PartialRuntime`] is its own, or its default.
#[async_trait]
impl<T: PartialRuntime> TeamRuntime for T {
    fn offer_definition(&self, definition: std::sync::Arc<agency_proto::org::SignedOrg>) {
        PartialRuntime::offer_definition(self, definition)
    }

    fn offer_figures(
        &self,
        team: &HostedTeam,
        as_of: String,
        figures: Vec<agency_proto::figures::KpiFigure>,
    ) {
        PartialRuntime::offer_figures(self, team, as_of, figures)
    }

    fn offer_needs_below(&self, team: &HostedTeam, below: Vec<agency_proto::needs::NeedsBelow>) {
        PartialRuntime::offer_needs_below(self, team, below)
    }

    async fn takes_needs_below(&self, team: &HostedTeam) -> bool {
        PartialRuntime::takes_needs_below(self, team).await
    }

    fn offer_tickets_elsewhere(
        &self,
        team: &HostedTeam,
        elsewhere: agency_proto::elsewhere::HandedElsewhere,
    ) {
        PartialRuntime::offer_tickets_elsewhere(self, team, elsewhere)
    }

    async fn takes_tickets_elsewhere(&self, team: &HostedTeam) -> bool {
        PartialRuntime::takes_tickets_elsewhere(self, team).await
    }

    async fn view(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        PartialRuntime::view(self, team).await
    }

    async fn view_with_team_turn(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        PartialRuntime::view_with_team_turn(self, team).await
    }

    async fn view_anew(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        PartialRuntime::view_anew(self, team).await
    }

    async fn decide(
        &self,
        team: &HostedTeam,
        decision: RuntimeDecision,
    ) -> Result<(), RuntimeError> {
        PartialRuntime::decide(self, team, decision).await
    }

    async fn token_usage(&self, team: &HostedTeam, days: u32) -> Result<TokenUsage, RuntimeError> {
        PartialRuntime::token_usage(self, team, days).await
    }

    async fn participant_metrics(
        &self,
        team: &HostedTeam,
        days: u32,
        utc_offset_minutes: i32,
    ) -> Result<ParticipantMetrics, RuntimeError> {
        PartialRuntime::participant_metrics(self, team, days, utc_offset_minutes).await
    }

    async fn members(&self, team: &HostedTeam) -> Result<RuntimeMembers, RuntimeError> {
        PartialRuntime::members(self, team).await
    }

    async fn activity(
        &self,
        team: &HostedTeam,
        since: &Timestamp,
        limit: u32,
    ) -> Result<Activity, RuntimeError> {
        PartialRuntime::activity(self, team, since, limit).await
    }

    async fn talk_setup(
        &self,
        team: &HostedTeam,
    ) -> Result<crate::talk_check::TalkSetup, RuntimeError> {
        PartialRuntime::talk_setup(self, team).await
    }

    async fn apply_settings(
        &self,
        team: &HostedTeam,
        settings: ApplySettings,
    ) -> Result<SettingsApplied, RuntimeError> {
        PartialRuntime::apply_settings(self, team, settings).await
    }

    async fn tickets(&self, team: &HostedTeam) -> Result<Tickets, RuntimeError> {
        PartialRuntime::tickets(self, team).await
    }

    async fn prioritize(
        &self,
        team: &HostedTeam,
        target: &str,
        priority: PriorityChoice,
        by: &Id,
        by_participant: Option<&str>,
    ) -> Result<(), RuntimeError> {
        PartialRuntime::prioritize(self, team, target, priority, by, by_participant).await
    }

    async fn create_ticket(
        &self,
        team: &HostedTeam,
        ticket: NewTicket,
    ) -> Result<TicketCreated, RuntimeError> {
        PartialRuntime::create_ticket(self, team, ticket).await
    }

    async fn change_task(&self, team: &HostedTeam, change: TaskChange) -> Result<(), RuntimeError> {
        PartialRuntime::change_task(self, team, change).await
    }

    async fn message(
        &self,
        team: &HostedTeam,
        message: agency_proto::conversation::RuntimeMessage,
    ) -> Result<(), RuntimeError> {
        PartialRuntime::message(self, team, message).await
    }

    async fn conversation(
        &self,
        team: &HostedTeam,
        after: Option<String>,
        limit: u32,
        wait_seconds: u32,
    ) -> Result<agency_proto::conversation::ConversationFeed, RuntimeError> {
        PartialRuntime::conversation(self, team, after, limit, wait_seconds).await
    }

    async fn move_ticket(
        &self,
        team: &HostedTeam,
        from: &str,
        target: &str,
        status: WorkStatus,
    ) -> Result<(), RuntimeError> {
        PartialRuntime::move_ticket(self, team, from, target, status).await
    }

    async fn ask(&self, team: &HostedTeam, from: &str, ask: Ask) -> Result<Asked, RuntimeError> {
        PartialRuntime::ask(self, team, from, ask).await
    }

    async fn reply(
        &self,
        team: &HostedTeam,
        from: &str,
        reply: AgentReply,
    ) -> Result<(), RuntimeError> {
        PartialRuntime::reply(self, team, from, reply).await
    }

    async fn close(
        &self,
        team: &HostedTeam,
        from: &str,
        close: AgentClose,
    ) -> Result<(), RuntimeError> {
        PartialRuntime::close(self, team, from, close).await
    }

    async fn agent_message(
        &self,
        team: &HostedTeam,
        message: agency_proto::agent_message::RuntimeMessageFromAgent,
    ) -> Result<(), RuntimeError> {
        PartialRuntime::agent_message(self, team, message).await
    }

    async fn talk_reply(
        &self,
        team: &HostedTeam,
        from: &str,
        reply: AgentTalkReply,
    ) -> Result<TalkReplied, RuntimeError> {
        PartialRuntime::talk_reply(self, team, from, reply).await
    }

    async fn described(&self, team: &HostedTeam) -> Result<Describe, RuntimeError> {
        PartialRuntime::described(self, team).await
    }

    async fn described_now(&self, team: &HostedTeam) -> Result<Describe, RuntimeError> {
        PartialRuntime::described_now(self, team).await
    }

    async fn node_ask(
        &self,
        team: &HostedTeam,
        from: &str,
        ask: Ask,
        write_id: Option<WriteId>,
    ) -> Result<Asked, NodeWriteError> {
        PartialRuntime::node_ask(self, team, from, ask, write_id).await
    }

    async fn node_close(
        &self,
        team: &HostedTeam,
        from: &str,
        close: AgentClose,
        write_id: Option<WriteId>,
    ) -> Result<(), NodeWriteError> {
        PartialRuntime::node_close(self, team, from, close, write_id).await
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
    impl PartialRuntime for Bare {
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
    fn a_partial_runtime_that_does_not_implement_the_nodes_writes_runs_none_of_them() {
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
        let bare: &dyn TeamRuntime = &Bare;
        let asked = bare.node_ask(&team, "rules", ask, None).now_or_never();
        assert_eq!(
            asked,
            Some(Err(not_listed(agency_proto::agent_tools::ASK_OP)))
        );
        let closed = bare.node_close(&team, "rules", close, None).now_or_never();
        assert_eq!(
            closed,
            Some(Err(not_listed(agency_proto::agent_tools::CLOSE_OP)))
        );
        for described in [
            bare.described(&team).now_or_never(),
            bare.described_now(&team).now_or_never(),
        ] {
            assert_eq!(
                described.map(|one| one.map_err(|error| error.status)),
                Some(Err(404))
            );
        }
    }

    fn app_team() -> HostedTeam {
        let id = |text: &str| Id::parse(text).expect("an id");
        HostedTeam::new(
            id("acme"),
            id("app"),
            id("alice"),
            RuntimeCommand::of(vec![]),
        )
    }

    /// A runtime that takes every offer, and names each one it was handed.
    #[derive(Default)]
    struct Offered(std::sync::Mutex<Vec<&'static str>>);

    impl Offered {
        fn note(&self, offer: &'static str) {
            self.0.lock().expect("the offers").push(offer);
        }
    }

    #[async_trait]
    impl PartialRuntime for Offered {
        fn offer_definition(&self, _: std::sync::Arc<agency_proto::org::SignedOrg>) {
            self.note("definition");
        }
        fn offer_figures(
            &self,
            _: &HostedTeam,
            _: String,
            _: Vec<agency_proto::figures::KpiFigure>,
        ) {
            self.note("figures");
        }
        fn offer_needs_below(&self, _: &HostedTeam, _: Vec<agency_proto::needs::NeedsBelow>) {
            self.note("needsBelow");
        }
        async fn takes_needs_below(&self, _: &HostedTeam) -> bool {
            true
        }
        fn offer_tickets_elsewhere(
            &self,
            _: &HostedTeam,
            _: agency_proto::elsewhere::HandedElsewhere,
        ) {
            self.note("ticketsElsewhere");
        }
        async fn takes_tickets_elsewhere(&self, _: &HostedTeam) -> bool {
            true
        }
        async fn view(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
            PartialRuntime::view(&Bare, team).await
        }
        async fn decide(
            &self,
            team: &HostedTeam,
            decision: RuntimeDecision,
        ) -> Result<(), RuntimeError> {
            PartialRuntime::decide(&Bare, team, decision).await
        }
        async fn token_usage(
            &self,
            team: &HostedTeam,
            days: u32,
        ) -> Result<TokenUsage, RuntimeError> {
            PartialRuntime::token_usage(&Bare, team, days).await
        }
        async fn activity(
            &self,
            team: &HostedTeam,
            since: &Timestamp,
            limit: u32,
        ) -> Result<Activity, RuntimeError> {
            PartialRuntime::activity(&Bare, team, since, limit).await
        }
        async fn talk_setup(
            &self,
            team: &HostedTeam,
        ) -> Result<crate::talk_check::TalkSetup, RuntimeError> {
            PartialRuntime::talk_setup(&Bare, team).await
        }
    }

    #[test]
    fn a_partial_runtimes_own_offers_are_handed_to_it_and_said_to_be_taken() {
        use agency_proto::org::{OrgDefinition, Root};
        use agency_proto::{AccountKey, Kind, Signed};
        let id = |text: &str| Id::parse(text).expect("an id");
        let key = AccountKey::from_seed([1; 32]);
        let definition = Signed::sign(
            Kind::Org,
            OrgDefinition::new(
                id("acme"),
                "Acme".into(),
                Root::new(id("alice"), key.public()),
                "2026-12-01T12:00:00Z".into(),
            ),
            id("alice"),
            &key,
        )
        .expect("a definition");
        let team = app_team();
        let offered = Offered::default();
        let runtime: &dyn TeamRuntime = &offered;
        runtime.offer_definition(std::sync::Arc::new(definition));
        runtime.offer_figures(&team, "2026-12-01".into(), vec![]);
        runtime.offer_needs_below(&team, vec![]);
        runtime.offer_tickets_elsewhere(&team, Default::default());
        assert_eq!(
            *offered.0.lock().expect("the offers"),
            ["definition", "figures", "needsBelow", "ticketsElsewhere"]
        );
        assert_eq!(runtime.takes_needs_below(&team).now_or_never(), Some(true));
        assert_eq!(
            runtime.takes_tickets_elsewhere(&team).now_or_never(),
            Some(true)
        );
    }

    #[test]
    fn a_partial_runtimes_refusal_of_a_decision_is_the_one_answered() {
        let decision = serde_json::from_value(serde_json::json!({
            "kind": "answer", "target": "r-1", "by": "alice", "payload": { "text": "", "choice": "a" }
        }))
        .expect("a decision");
        let bare: &dyn TeamRuntime = &Bare;
        assert_eq!(
            bare.decide(&app_team(), decision).now_or_never(),
            Some(Err(not_offered("decide")))
        );
    }

    #[test]
    fn a_partial_runtime_that_does_not_implement_the_offers_takes_none_of_them() {
        let team = app_team();
        let bare: &dyn TeamRuntime = &Bare;
        assert_eq!(bare.takes_needs_below(&team).now_or_never(), Some(false));
        assert_eq!(
            bare.takes_tickets_elsewhere(&team).now_or_never(),
            Some(false)
        );
    }

    #[test]
    fn a_partial_runtime_answers_each_write_it_does_not_implement_as_one_that_does_not_list_it() {
        use agency_proto::agent_message::{MessageFromAgent, RuntimeMessageFromAgent};
        use agency_proto::conversation::RuntimeMessage;
        use agency_proto::message::Message;
        use agency_proto::org::{OrgDefinition, Root};
        use agency_proto::{AccountKey, EnvelopeId, Kind, Signed};
        let id = |text: &str| Id::parse(text).expect("an id");
        let team = HostedTeam::new(
            id("acme"),
            id("app"),
            id("alice"),
            RuntimeCommand::of(vec![]),
        );
        let key = AccountKey::from_seed([1; 32]);
        let at = "2026-12-01T12:00:00Z";
        let expires_at = Timestamp::parse(at).expect("a time");
        let definition = Signed::sign(
            Kind::Org,
            OrgDefinition::new(
                id("acme"),
                "Acme".into(),
                Root::new(id("alice"), key.public()),
                at.into(),
            ),
            id("alice"),
            &key,
        )
        .expect("a definition");
        let signed = Signed::sign(
            Kind::Message,
            Message {
                id: EnvelopeId::from_bytes([1; 16]),
                org: id("acme"),
                team: id("app"),
                to: "author".into(),
                text: "hi".into(),
                in_reply_to: None,
                account: id("alice"),
                at: at.into(),
            },
            id("alice"),
            &key,
        )
        .expect("a message");
        let message = RuntimeMessage {
            signed,
            definition,
            by: id("alice"),
            by_participant: "owner".into(),
            by_label: "Alice".into(),
            expires_at: expires_at.clone(),
        };
        let from_agent = RuntimeMessageFromAgent {
            message: MessageFromAgent {
                id: EnvelopeId::from_bytes([2; 16]),
                org: id("acme"),
                team: id("app"),
                to: "author".into(),
                from_team: id("web"),
                from: "reviewer".into(),
                text: "hi".into(),
                in_reply_to: None,
                at: at.into(),
            },
            expires_at,
        };
        let reply = AgentReply {
            request: "r-1".into(),
            text: "yes".into(),
        };
        let close = AgentClose {
            request: "r-1".into(),
            note: None,
        };
        let talk = AgentTalkReply {
            in_reply_to: EnvelopeId::from_bytes([3; 16]),
            text: "hi".into(),
        };
        let refused = |status: u16, message: &str| {
            Some(Err::<(), _>(RuntimeError {
                status,
                message: message.into(),
            }))
        };
        let bare: &dyn TeamRuntime = &Bare;
        let alice = id("alice");
        assert_eq!(
            bare.prioritize(&team, "t-1", PriorityChoice::High, &alice, None)
                .now_or_never(),
            refused(404, "the team runtime does not take priorities")
        );
        assert_eq!(
            bare.message(&team, message).now_or_never(),
            refused(404, "the team runtime takes no messages")
        );
        assert_eq!(
            bare.reply(&team, "author", reply).now_or_never(),
            Some(Err(not_offered(agency_proto::agent_tools::REPLY_OP)))
        );
        assert_eq!(
            bare.close(&team, "author", close).now_or_never(),
            Some(Err(not_offered(agency_proto::agent_tools::CLOSE_OP)))
        );
        assert_eq!(
            bare.agent_message(&team, from_agent).now_or_never(),
            Some(Err(not_offered(
                agency_proto::agent_message::AGENT_MESSAGE_OP
            )))
        );
        assert_eq!(
            bare.talk_reply(&team, "author", talk).now_or_never(),
            Some(Err(not_offered(agency_proto::agent_tools::TALK_REPLY_OP)))
        );
        assert_eq!(
            bare.move_ticket(&team, "author", "t-1", WorkStatus::Done)
                .now_or_never(),
            Some(Err(not_offered(agency_proto::agent_tools::MOVE_TICKET_OP)))
        );
    }
}
