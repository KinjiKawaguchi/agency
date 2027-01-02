//! The calls the node makes, timed (docs/protocol.md, "Metrics"): to another node, to a team's runtime, to a
//! push service, and to GitHub. Each port is wrapped in a decorator that times one call and adds it to a
//! `call` series, so that a slow runtime or a slow peer shows up as itself and not as a slow route.
//!
//! A name is a fixed phrase from the lists below, never an id, a path, an address, or a message; the one
//! thing that varies is the `peer` of a call to another node, which is the host of its origin and nothing
//! more (no port, no user information, no path). What a call answered is never kept, only how long it took
//! and how it ended: `ok`, `error`, `timeout`, or, for a peer, the class of its HTTP status.
use super::{Recorder, SeriesKey};
use crate::github::{Gh, GhError};
use agency_core::config::HostedTeam;
use agency_core::funding_overview::PeerFunding;
use agency_core::ports::{DefinitionAccess, Notifier, PeerError, Peers, TeamRuntime, ViewRead};
use agency_core::push::{Notice, PushError};
use agency_core::read_auth::ReadAuth;
use agency_core::web_push::WebSubscription;
use agency_proto::about::About;
use agency_proto::activity::Activity;
use agency_proto::client::{PushToken, VapidKey};
use agency_proto::effort::Effort;
use agency_proto::evaluation::Evaluation;
use agency_proto::metrics::SeriesKind;
use agency_proto::org::{SignedOrg, Versions};
use agency_proto::participant_metrics::ParticipantMetrics;
use agency_proto::prioritize::PriorityChoice;
use agency_proto::request_talk::RequestsInTalk;
use agency_proto::root_change::RootAnswer;
use agency_proto::runtime::RuntimeError;
use agency_proto::tickets::Tickets;
use agency_proto::timeline::Timelines;
use agency_proto::{
    DeviceChange, Envelope, Id, JoinRequest, RuntimeDecision, Signed, TeamView, Timestamp,
    TokenUsage,
};
use async_trait::async_trait;
use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A call that failed within this share (a twentieth) of its time limit of the limit counts as having run out
/// of time: the limit is where the other side stops waiting, and a clock reads a little short of it.
const TIMEOUT_MARGIN_DIVISOR: u32 = 20;

/// Runs `call` and adds it to the series `name` (and `peer`), with the status `status_of` gives it from the
/// answer and the time it took, or to none when it gives `None`.
async fn measure<T, E>(
    recorder: &Recorder,
    name: &str,
    peer: Option<String>,
    call: impl Future<Output = Result<T, E>>,
    status_of: impl FnOnce(&Result<T, E>, Duration) -> Option<&'static str>,
) -> Result<T, E> {
    let started = Instant::now();
    let answer = call.await;
    let elapsed = started.elapsed();
    if let Some(status) = status_of(&answer, elapsed) {
        let key = SeriesKey::new(SeriesKind::Call, name, status);
        recorder.record(
            match peer {
                Some(peer) => key.with_peer(peer),
                None => key,
            },
            elapsed,
        );
    }
    answer
}

/// A failure after the whole time a call is given (to within a twentieth of it) is a time-out; any other is an
/// error.
fn failure(elapsed: Duration, timeout: Duration) -> &'static str {
    match elapsed + timeout / TIMEOUT_MARGIN_DIVISOR >= timeout {
        true => "timeout",
        false => "error",
    }
}

/// The host of a node's origin, and nothing else of it: no scheme, user information, port, or path.
fn host_of(origin: &str) -> Option<String> {
    reqwest::Url::parse(origin)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
}

// ── Other nodes ──

/// `Peers`, timed: the series `peer <method>` with the host of the node called as its `peer`.
pub struct TimedPeers<P> {
    inner: P,
    recorder: Recorder,
    timeout: Duration,
}

impl<P> TimedPeers<P> {
    /// `timeout` is the time `inner` gives a call; a call that fails after it is a time-out.
    pub fn new(inner: P, recorder: Recorder, timeout: Duration) -> Self {
        Self {
            inner,
            recorder,
            timeout,
        }
    }

    async fn call<T>(
        &self,
        name: &str,
        node: &str,
        call: impl Future<Output = Result<T, PeerError>>,
    ) -> Result<T, PeerError> {
        let timeout = self.timeout;
        measure(
            &self.recorder,
            name,
            host_of(node),
            call,
            |answer, elapsed| {
                Some(match answer {
                    Ok(_) => "2xx",
                    Err(PeerError::Status { status, .. }) => match status / 100 {
                        2 => "2xx",
                        3 => "3xx",
                        4 => "4xx",
                        5 => "5xx",
                        _ => "error",
                    },
                    Err(
                        PeerError::Unreachable(_)
                        | PeerError::Unread(_)
                        | PeerError::NotConnected(_)
                        | PeerError::Unopened(_),
                    ) => failure(elapsed, timeout),
                })
            },
        )
        .await
    }
}

#[async_trait]
impl<P: Peers> Peers for TimedPeers<P> {
    async fn get_view(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
        have: Option<&str>,
    ) -> Result<ViewRead, PeerError> {
        self.call(
            "peer get_view",
            node,
            self.inner.get_view(node, path, auth, have),
        )
        .await
    }

    async fn get_usage(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<TokenUsage, PeerError> {
        self.call(
            "peer get_usage",
            node,
            self.inner.get_usage(node, path, auth),
        )
        .await
    }

    async fn get_timelines(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Timelines, PeerError> {
        let read = self.inner.get_timelines(node, path, auth);
        self.call("peer get_timelines", node, read).await
    }

    async fn get_activity(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Activity, PeerError> {
        let read = self.inner.get_activity(node, path, auth);
        self.call("peer get_activity", node, read).await
    }

    async fn get_conversations(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<agency_proto::conversation::ConversationFeed, PeerError> {
        let read = self.inner.get_conversations(node, path, auth);
        self.call("peer get_conversations", node, read).await
    }

    async fn get_requests_in_talk(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<RequestsInTalk, PeerError> {
        let read = self.inner.get_requests_in_talk(node, path, auth);
        self.call("peer get_requests_in_talk", node, read).await
    }

    async fn get_evaluation(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Evaluation, PeerError> {
        let read = self.inner.get_evaluation(node, path, auth);
        self.call("peer get_evaluation", node, read).await
    }

    async fn get_effort(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Effort, PeerError> {
        self.call(
            "peer get_effort",
            node,
            self.inner.get_effort(node, path, auth),
        )
        .await
    }

    async fn get_tickets(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Tickets, PeerError> {
        self.call(
            "peer get_tickets",
            node,
            self.inner.get_tickets(node, path, auth),
        )
        .await
    }

    async fn get_funding(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<PeerFunding, PeerError> {
        self.call(
            "peer get_funding",
            node,
            self.inner.get_funding(node, path, auth),
        )
        .await
    }

    async fn get_convergence(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<agency_core::convergence::PeerConvergence, PeerError> {
        self.call(
            "peer get_convergence",
            node,
            self.inner.get_convergence(node, path, auth),
        )
        .await
    }

    async fn get_about(&self, node: &str, path: &str, auth: &ReadAuth) -> Result<About, PeerError> {
        self.call(
            "peer get_about",
            node,
            self.inner.get_about(node, path, auth),
        )
        .await
    }

    async fn get_definition(
        &self,
        node: &str,
        path: &str,
        access: &DefinitionAccess,
    ) -> Result<SignedOrg, PeerError> {
        let read = self.inner.get_definition(node, path, access);
        self.call("peer get_definition", node, read).await
    }

    async fn get_versions(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Versions, PeerError> {
        let read = self.inner.get_versions(node, path, auth);
        self.call("peer get_versions", node, read).await
    }

    async fn post_envelope(
        &self,
        node: &str,
        path: &str,
        envelope: &Signed<Envelope>,
    ) -> Result<(), PeerError> {
        let send = self.inner.post_envelope(node, path, envelope);
        self.call("peer post_envelope", node, send).await
    }

    async fn post_message(
        &self,
        node: &str,
        path: &str,
        message: &Signed<agency_proto::Message>,
    ) -> Result<(), PeerError> {
        let send = self.inner.post_message(node, path, message);
        self.call("peer post_message", node, send).await
    }

    async fn post_agent_notice(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<(), PeerError> {
        let send = self.inner.post_agent_notice(node, path, auth);
        self.call("peer post_agent_notice", node, send).await
    }

    async fn get_agent_message(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<agency_proto::agent_message::MessageFromAgent, PeerError> {
        let read = self.inner.get_agent_message(node, path, auth);
        self.call("peer get_agent_message", node, read).await
    }

    async fn get_agent_message_copies(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<agency_core::agent_messages::TeamCopies, PeerError> {
        let read = self.inner.get_agent_message_copies(node, path, auth);
        self.call("peer get_agent_message_copies", node, read).await
    }

    async fn post_definition(
        &self,
        node: &str,
        path: &str,
        doc: &SignedOrg,
    ) -> Result<(), PeerError> {
        let send = self.inner.post_definition(node, path, doc);
        self.call("peer post_definition", node, send).await
    }

    async fn post_unit_version(
        &self,
        node: &str,
        path: &str,
        doc: &SignedOrg,
    ) -> Result<RootAnswer, PeerError> {
        let send = self.inner.post_unit_version(node, path, doc);
        self.call("peer post_unit_version", node, send).await
    }

    async fn post_device_change(
        &self,
        node: &str,
        path: &str,
        change: &Signed<DeviceChange>,
    ) -> Result<RootAnswer, PeerError> {
        let send = self.inner.post_device_change(node, path, change);
        self.call("peer post_device_change", node, send).await
    }

    async fn post_join(
        &self,
        node: &str,
        path: &str,
        request: &Signed<JoinRequest>,
    ) -> Result<RootAnswer, PeerError> {
        let send = self.inner.post_join(node, path, request);
        self.call("peer post_join", node, send).await
    }

    async fn get_join(&self, node: &str, path: &str) -> Result<RootAnswer, PeerError> {
        self.call("peer get_join", node, self.inner.get_join(node, path))
            .await
    }
}

// ── Team runtimes ──

/// `TeamRuntime`, timed: the series `runtime <op>`, for every op but `decide`, which the command runtime times
/// itself. A runtime that does not offer an op answers 404 without running anything, and that is no call to time.
pub struct TimedRuntime {
    inner: Arc<dyn TeamRuntime>,
    recorder: Recorder,
    timeout: Duration,
}

impl TimedRuntime {
    /// `timeout` is the time `inner` gives a call; a call that fails after it is a time-out.
    pub fn new(inner: Arc<dyn TeamRuntime>, recorder: Recorder, timeout: Duration) -> Self {
        Self {
            inner,
            recorder,
            timeout,
        }
    }

    async fn call<T>(
        &self,
        name: &str,
        call: impl Future<Output = Result<T, RuntimeError>>,
    ) -> Result<T, RuntimeError> {
        let timeout = self.timeout;
        measure(
            &self.recorder,
            name,
            None,
            call,
            |answer, elapsed| match answer {
                Ok(_) => Some("ok"),
                Err(error) if error.status == 404 => None,
                Err(_) => Some(failure(elapsed, timeout)),
            },
        )
        .await
    }
}

#[async_trait]
impl TeamRuntime for TimedRuntime {
    fn offer_definition(&self, definition: std::sync::Arc<agency_proto::org::SignedOrg>) {
        self.inner.offer_definition(definition);
    }

    fn offer_figures(
        &self,
        team: &HostedTeam,
        as_of: String,
        figures: Vec<agency_proto::figures::KpiFigure>,
    ) {
        self.inner.offer_figures(team, as_of, figures);
    }

    fn offer_needs_below(&self, team: &HostedTeam, below: Vec<agency_proto::needs::NeedsBelow>) {
        self.inner.offer_needs_below(team, below);
    }

    async fn takes_needs_below(&self, team: &HostedTeam) -> bool {
        self.inner.takes_needs_below(team).await
    }

    fn offer_tickets_elsewhere(
        &self,
        team: &HostedTeam,
        elsewhere: agency_proto::elsewhere::HandedElsewhere,
    ) {
        self.inner.offer_tickets_elsewhere(team, elsewhere);
    }

    async fn takes_tickets_elsewhere(&self, team: &HostedTeam) -> bool {
        self.inner.takes_tickets_elsewhere(team).await
    }

    async fn view(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        self.call("runtime view", self.inner.view(team)).await
    }

    async fn view_with_team_turn(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        self.call("runtime view", self.inner.view_with_team_turn(team))
            .await
    }

    async fn view_anew(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        self.call("runtime view", self.inner.view_anew(team)).await
    }

    async fn decide(
        &self,
        team: &HostedTeam,
        decision: RuntimeDecision,
    ) -> Result<(), RuntimeError> {
        // Not timed here: the command runtime times each delivery of a decision itself (`recording`), as the series
        // `runtime decide`, and a second measurement would count every delivery twice.
        self.inner.decide(team, decision).await
    }

    async fn token_usage(&self, team: &HostedTeam, days: u32) -> Result<TokenUsage, RuntimeError> {
        self.call("runtime usage", self.inner.token_usage(team, days))
            .await
    }

    async fn participant_metrics(
        &self,
        team: &HostedTeam,
        days: u32,
        utc_offset_minutes: i32,
    ) -> Result<ParticipantMetrics, RuntimeError> {
        let read = self
            .inner
            .participant_metrics(team, days, utc_offset_minutes);
        self.call("runtime participantMetrics", read).await
    }

    async fn members(
        &self,
        team: &HostedTeam,
    ) -> Result<agency_proto::runtime_members::RuntimeMembers, RuntimeError> {
        self.call("runtime members", self.inner.members(team)).await
    }

    async fn activity(
        &self,
        team: &HostedTeam,
        since: &Timestamp,
        limit: u32,
    ) -> Result<Activity, RuntimeError> {
        self.call("runtime activity", self.inner.activity(team, since, limit))
            .await
    }

    async fn tickets(&self, team: &HostedTeam) -> Result<Tickets, RuntimeError> {
        self.call("runtime tickets", self.inner.tickets(team)).await
    }

    async fn apply_settings(
        &self,
        team: &HostedTeam,
        settings: agency_proto::team_settings::ApplySettings,
    ) -> Result<agency_proto::team_settings::SettingsApplied, RuntimeError> {
        self.call(
            "runtime applySettings",
            self.inner.apply_settings(team, settings),
        )
        .await
    }

    async fn talk_setup(
        &self,
        team: &HostedTeam,
    ) -> Result<agency_core::talk_check::TalkSetup, RuntimeError> {
        self.call("runtime talkSettings", self.inner.talk_setup(team))
            .await
    }

    async fn prioritize(
        &self,
        team: &HostedTeam,
        target: &str,
        priority: PriorityChoice,
        by: &Id,
        by_participant: Option<&str>,
    ) -> Result<(), RuntimeError> {
        self.call(
            "runtime prioritize",
            self.inner
                .prioritize(team, target, priority, by, by_participant),
        )
        .await
    }

    async fn move_ticket(
        &self,
        team: &HostedTeam,
        from: &str,
        target: &str,
        status: agency_proto::view::WorkStatus,
    ) -> Result<(), RuntimeError> {
        self.call(
            "runtime moveTicket",
            self.inner.move_ticket(team, from, target, status),
        )
        .await
    }

    async fn create_ticket(
        &self,
        team: &HostedTeam,
        ticket: agency_proto::create_ticket::NewTicket,
    ) -> Result<agency_proto::create_ticket::TicketCreated, RuntimeError> {
        self.call(
            "runtime createTicket",
            self.inner.create_ticket(team, ticket),
        )
        .await
    }

    async fn change_task(
        &self,
        team: &HostedTeam,
        change: agency_proto::ticket_change::TaskChange,
    ) -> Result<(), RuntimeError> {
        let name = match change {
            agency_proto::ticket_change::TaskChange::Status(_) => "runtime setStatus",
            agency_proto::ticket_change::TaskChange::Assignee(_) => "runtime assign",
        };
        self.call(name, self.inner.change_task(team, change)).await
    }

    async fn message(
        &self,
        team: &HostedTeam,
        message: agency_proto::conversation::RuntimeMessage,
    ) -> Result<(), RuntimeError> {
        self.call("runtime message", self.inner.message(team, message))
            .await
    }

    async fn conversation(
        &self,
        team: &HostedTeam,
        after: Option<String>,
        limit: u32,
        wait_seconds: u32,
    ) -> Result<agency_proto::conversation::ConversationFeed, RuntimeError> {
        self.call(
            "runtime conversation",
            self.inner.conversation(team, after, limit, wait_seconds),
        )
        .await
    }

    // The three writes of an agent are timed by the command runtime itself (`agent_write`), as `decide` is.
    async fn ask(
        &self,
        team: &HostedTeam,
        from: &str,
        ask: agency_proto::agent_tools::Ask,
    ) -> Result<agency_proto::agent_tools::Asked, RuntimeError> {
        self.inner.ask(team, from, ask).await
    }

    async fn reply(
        &self,
        team: &HostedTeam,
        from: &str,
        reply: agency_proto::agent_tools::AgentReply,
    ) -> Result<(), RuntimeError> {
        self.inner.reply(team, from, reply).await
    }

    async fn close(
        &self,
        team: &HostedTeam,
        from: &str,
        close: agency_proto::agent_tools::AgentClose,
    ) -> Result<(), RuntimeError> {
        self.inner.close(team, from, close).await
    }

    // The node's own writes and the descriptions they are decided by are timed by the command runtime (`node_write`).
    async fn described(
        &self,
        team: &HostedTeam,
    ) -> Result<agency_proto::runtime::Describe, RuntimeError> {
        self.inner.described(team).await
    }

    async fn described_now(
        &self,
        team: &HostedTeam,
    ) -> Result<agency_proto::runtime::Describe, RuntimeError> {
        self.inner.described_now(team).await
    }

    async fn node_ask(
        &self,
        team: &HostedTeam,
        from: &str,
        ask: agency_proto::agent_tools::Ask,
        write_id: Option<agency_proto::runtime::WriteId>,
    ) -> Result<agency_proto::agent_tools::Asked, agency_core::ports::NodeWriteError> {
        self.inner.node_ask(team, from, ask, write_id).await
    }

    async fn node_close(
        &self,
        team: &HostedTeam,
        from: &str,
        close: agency_proto::agent_tools::AgentClose,
        write_id: Option<agency_proto::runtime::WriteId>,
    ) -> Result<(), agency_core::ports::NodeWriteError> {
        self.inner.node_close(team, from, close, write_id).await
    }

    async fn talk_reply(
        &self,
        team: &HostedTeam,
        from: &str,
        reply: agency_proto::agent_tools::AgentTalkReply,
    ) -> Result<agency_proto::agent_tools::TalkReplied, RuntimeError> {
        self.inner.talk_reply(team, from, reply).await
    }

    async fn agent_message(
        &self,
        team: &HostedTeam,
        message: agency_proto::agent_message::RuntimeMessageFromAgent,
    ) -> Result<(), RuntimeError> {
        self.inner.agent_message(team, message).await
    }
}

// ── Push services ──

/// Which of a notifier's two ways to a device a `TimedNotifier` times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// To an iPhone through APNs: `apns send` and `apns desk_changed`.
    Apns,
    /// To a browser through its push service: `webpush send` and `webpush send_many`.
    WebPush,
}

/// `Notifier`, timed on one of its ways (the other way is passed on as it is, so that a notifier made of two,
/// APNs and Web Push, is timed once on each). A token or a subscription that is gone is the service's answer,
/// `4xx`; it did not fail. A batch of subscriptions is one call: `error` when any of them failed. Wrap only a
/// notifier that sends: one that sends nothing has nothing to time.
pub struct TimedNotifier<N> {
    inner: N,
    recorder: Recorder,
    way: Way,
}

impl<N> TimedNotifier<N> {
    /// Times the sends to an iPhone.
    pub fn apns(inner: N, recorder: Recorder) -> Self {
        Self {
            inner,
            recorder,
            way: Way::Apns,
        }
    }

    /// Times the sends to a browser.
    pub fn web_push(inner: N, recorder: Recorder) -> Self {
        Self {
            inner,
            recorder,
            way: Way::WebPush,
        }
    }

    async fn call(
        &self,
        name: &str,
        call: impl Future<Output = Result<(), PushError>>,
    ) -> Result<(), PushError> {
        measure(&self.recorder, name, None, call, |answer, _| {
            Some(match answer {
                Ok(()) => "ok",
                Err(PushError::Gone) => "4xx",
                Err(PushError::Failed(_)) => "error",
            })
        })
        .await
    }
}

#[async_trait]
impl<N: Notifier> Notifier for TimedNotifier<N> {
    async fn send(&self, token: &PushToken, notice: &Notice) -> Result<(), PushError> {
        let send = self.inner.send(token, notice);
        match self.way {
            Way::Apns => self.call("apns send", send).await,
            Way::WebPush => send.await,
        }
    }

    fn web_push_key(&self) -> Option<VapidKey> {
        self.inner.web_push_key()
    }

    async fn send_desk_changed(&self, token: &PushToken) -> Result<(), PushError> {
        let send = self.inner.send_desk_changed(token);
        match self.way {
            Way::Apns => self.call("apns desk_changed", send).await,
            Way::WebPush => send.await,
        }
    }

    fn web_push_check_keys(&self, p256dh: &str, auth: &str) -> Result<(), String> {
        self.inner.web_push_check_keys(p256dh, auth)
    }

    async fn send_web_many(
        &self,
        subscriptions: &[WebSubscription],
        notice: &Notice,
    ) -> Vec<Result<(), PushError>> {
        let started = Instant::now();
        let answers = self.inner.send_web_many(subscriptions, notice).await;
        if self.way == Way::WebPush && !subscriptions.is_empty() {
            let status = match answers.iter().all(Result::is_ok) {
                true => "ok",
                false => "error",
            };
            let key = SeriesKey::new(SeriesKind::Call, "webpush send_many", status);
            self.recorder.record(key, started.elapsed());
        }
        answers
    }

    async fn send_web(
        &self,
        subscription: &WebSubscription,
        notice: &Notice,
    ) -> Result<(), PushError> {
        let send = self.inner.send_web(subscription, notice);
        match self.way {
            Way::Apns => send.await,
            Way::WebPush => self.call("webpush send", send).await,
        }
    }
}

// ── GitHub ──

/// `Gh`, timed: the series `github graphql` and `github api` (a read of the REST API), one for each time the
/// command runs. A read the cache answers never gets here.
pub struct TimedGh<G> {
    inner: G,
    recorder: Recorder,
}

impl<G> TimedGh<G> {
    pub fn new(inner: G, recorder: Recorder) -> Self {
        Self { inner, recorder }
    }
}

#[async_trait]
impl<G: Gh> Gh for TimedGh<G> {
    async fn run(&self, args: &[String]) -> Result<String, GhError> {
        let name = match args.iter().any(|arg| arg == "graphql") {
            true => "github graphql",
            false => "github api",
        };
        measure(
            &self.recorder,
            name,
            None,
            self.inner.run(args),
            |answer, _| {
                Some(match answer {
                    Ok(_) => "ok",
                    Err(GhError::TimedOut) => "timeout",
                    Err(_) => "error",
                })
            },
        )
        .await
    }
}

#[cfg(test)]
mod tests;
