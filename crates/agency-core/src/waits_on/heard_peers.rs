//! The peers port with a memory: every call to another node goes through here, so that whether the node answered is noted
//! in one place (`Heard`), whatever was asked and by whom.
use super::heard::{Heard, Try};
use crate::error::Result;
use crate::ports::{Clock, DefinitionAccess, PeerError, Peers, Sign, ViewRead};
use crate::read_auth::ReadAuth;
use agency_proto::about::About;
use agency_proto::activity::Activity;
use agency_proto::effort::Effort;
use agency_proto::evaluation::Evaluation;
use agency_proto::org::{SignedOrg, Versions};
use agency_proto::request_talk::RequestsInTalk;
use agency_proto::root_change::RootAnswer;
use agency_proto::tickets::Tickets;
use agency_proto::timeline::Timelines;
use agency_proto::{DeviceChange, Envelope, JoinRequest, Signed, TokenUsage};
use async_trait::async_trait;
use std::future::Future;
use std::sync::Arc;

pub(crate) struct HeardPeers {
    inner: Arc<dyn Peers>,
    heard: Arc<Heard>,
    clock: Arc<dyn Clock>,
}

impl HeardPeers {
    pub(crate) fn new(inner: Arc<dyn Peers>, heard: Arc<Heard>, clock: Arc<dyn Clock>) -> Self {
        Self {
            inner,
            heard,
            clock,
        }
    }

    /// A call that may wait for a team's runtime behind the node.
    async fn any<T>(
        &self,
        node: &str,
        call: impl Future<Output = Result<T, PeerError>>,
    ) -> Result<T, PeerError> {
        self.noted(node, false, call).await
    }

    /// A call that the node answers from what it keeps.
    async fn alone<T>(
        &self,
        node: &str,
        call: impl Future<Output = Result<T, PeerError>>,
    ) -> Result<T, PeerError> {
        self.noted(node, true, call).await
    }

    async fn noted<T>(
        &self,
        node: &str,
        is_from_the_node_alone: bool,
        call: impl Future<Output = Result<T, PeerError>>,
    ) -> Result<T, PeerError> {
        let tried = Try {
            asked_at: self.clock.now(),
            is_from_the_node_alone,
        };
        let given = call.await;
        let sign = given
            .as_ref()
            .map_or_else(PeerError::sign, |_| Sign::Answered);
        self.heard.note(node, tried, sign, self.clock.now());
        given
    }
}

#[async_trait]
impl Peers for HeardPeers {
    async fn get_view(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
        have: Option<&str>,
    ) -> Result<ViewRead, PeerError> {
        let call = self.inner.get_view(node, path, auth, have);
        self.any(node, call).await
    }

    async fn get_usage(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<TokenUsage, PeerError> {
        let call = self.inner.get_usage(node, path, auth);
        self.any(node, call).await
    }

    async fn get_timelines(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Timelines, PeerError> {
        let call = self.inner.get_timelines(node, path, auth);
        self.any(node, call).await
    }

    async fn get_activity(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Activity, PeerError> {
        let call = self.inner.get_activity(node, path, auth);
        self.any(node, call).await
    }

    async fn get_conversations(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<agency_proto::conversation::ConversationFeed, PeerError> {
        let call = self.inner.get_conversations(node, path, auth);
        self.any(node, call).await
    }

    async fn get_requests_in_talk(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<RequestsInTalk, PeerError> {
        let call = self.inner.get_requests_in_talk(node, path, auth);
        self.any(node, call).await
    }

    async fn get_evaluation(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Evaluation, PeerError> {
        let call = self.inner.get_evaluation(node, path, auth);
        self.any(node, call).await
    }

    async fn get_effort(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Effort, PeerError> {
        let call = self.inner.get_effort(node, path, auth);
        self.any(node, call).await
    }

    async fn get_tickets(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Tickets, PeerError> {
        let call = self.inner.get_tickets(node, path, auth);
        self.any(node, call).await
    }

    async fn get_funding(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<crate::funding_overview::PeerFunding, PeerError> {
        let call = self.inner.get_funding(node, path, auth);
        self.any(node, call).await
    }

    async fn get_convergence(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<crate::convergence::PeerConvergence, PeerError> {
        let call = self.inner.get_convergence(node, path, auth);
        self.any(node, call).await
    }

    async fn get_about(&self, node: &str, path: &str, auth: &ReadAuth) -> Result<About, PeerError> {
        let call = self.inner.get_about(node, path, auth);
        self.alone(node, call).await
    }

    async fn get_definition(
        &self,
        node: &str,
        path: &str,
        access: &DefinitionAccess,
    ) -> Result<SignedOrg, PeerError> {
        let call = self.inner.get_definition(node, path, access);
        self.alone(node, call).await
    }

    async fn get_versions(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Versions, PeerError> {
        let call = self.inner.get_versions(node, path, auth);
        self.any(node, call).await
    }

    async fn post_envelope(
        &self,
        node: &str,
        path: &str,
        envelope: &Signed<Envelope>,
    ) -> Result<(), PeerError> {
        let call = self.inner.post_envelope(node, path, envelope);
        self.any(node, call).await
    }

    async fn post_definition(
        &self,
        node: &str,
        path: &str,
        doc: &SignedOrg,
    ) -> Result<(), PeerError> {
        let call = self.inner.post_definition(node, path, doc);
        self.any(node, call).await
    }

    async fn post_unit_version(
        &self,
        node: &str,
        path: &str,
        doc: &SignedOrg,
    ) -> Result<RootAnswer, PeerError> {
        let call = self.inner.post_unit_version(node, path, doc);
        self.any(node, call).await
    }

    async fn post_message(
        &self,
        node: &str,
        path: &str,
        message: &Signed<agency_proto::Message>,
    ) -> Result<(), PeerError> {
        let call = self.inner.post_message(node, path, message);
        self.any(node, call).await
    }

    async fn post_agent_notice(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<(), PeerError> {
        let call = self.inner.post_agent_notice(node, path, auth);
        self.any(node, call).await
    }

    async fn get_agent_message(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<agency_proto::agent_message::MessageFromAgent, PeerError> {
        let call = self.inner.get_agent_message(node, path, auth);
        self.any(node, call).await
    }

    async fn get_agent_message_copies(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<crate::agent_messages::TeamCopies, PeerError> {
        let call = self.inner.get_agent_message_copies(node, path, auth);
        self.any(node, call).await
    }

    async fn post_device_change(
        &self,
        node: &str,
        path: &str,
        change: &Signed<DeviceChange>,
    ) -> Result<RootAnswer, PeerError> {
        let call = self.inner.post_device_change(node, path, change);
        self.any(node, call).await
    }

    async fn post_join(
        &self,
        node: &str,
        path: &str,
        request: &Signed<JoinRequest>,
    ) -> Result<RootAnswer, PeerError> {
        let call = self.inner.post_join(node, path, request);
        self.any(node, call).await
    }

    async fn get_join(&self, node: &str, path: &str) -> Result<RootAnswer, PeerError> {
        let call = self.inner.get_join(node, path);
        self.any(node, call).await
    }
}
