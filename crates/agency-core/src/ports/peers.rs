//! Other nodes: what this node reads from and sends to the node a team or an org runs on.
use crate::error::Result;
use crate::read_auth::ReadAuth;
use agency_proto::about::About;
use agency_proto::activity::Activity;
use agency_proto::effort::Effort;
use agency_proto::evaluation::Evaluation;
use agency_proto::org::{SignedOrg, Versions};
use agency_proto::refusal::RefusalCode;
use agency_proto::request_talk::RequestsInTalk;
use agency_proto::root_change::RootAnswer;
use agency_proto::runtime::RuntimeError;
use agency_proto::tickets::Tickets;
use agency_proto::timeline::Timelines;
use agency_proto::view::FederatedView;
use agency_proto::{DeviceChange, Envelope, JoinRequest, Signed, TokenUsage};
use async_trait::async_trait;

/// Why another node did not accept a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PeerError {
    /// The node answered with this HTTP status.
    Status {
        status: u16,
        message: String,
        /// The reason the node named beside its sentence, when it is one this node knows.
        code: Option<RefusalCode>,
    },
    /// Nothing came back of the node's own.
    Unreachable(String),
    /// An answer came that this node could not read: too long, broken off, or not what was asked for.
    Unread(String),
    /// This node did not connect: it has no address for the node that it may connect to.
    NotConnected(String),
    /// No connection to the node came about, so it was given nothing.
    Unopened(String),
}

/// What a try says of the node it went to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Answered,
    Silent,
    /// Nothing, since the node was not asked.
    Nothing,
}

impl PeerError {
    /// What this failure says of the node: only one that gave no answer at all is silent.
    pub fn sign(&self) -> Sign {
        match self {
            Self::Status { .. } | Self::Unread(_) => Sign::Answered,
            Self::Unreachable(_) | Self::Unopened(_) => Sign::Silent,
            Self::NotConnected(_) => Sign::Nothing,
        }
    }

    /// The reason code of this failure, set from what this node saw (a status, a read that failed), never from the words
    /// of the other node. A `404` is what a node answers for a route it does not serve.
    pub fn code(&self) -> agency_proto::reason::ReasonCode {
        use agency_proto::reason::ReasonCode;
        match self {
            Self::Status { status: 404, .. } => ReasonCode::NotServed,
            Self::Status { .. } => ReasonCode::Refused,
            Self::Unreachable(_) | Self::Unread(_) | Self::NotConnected(_) | Self::Unopened(_) => {
                ReasonCode::CouldNotReach
            }
        }
    }

    /// Whether this is a refusal without a sentence of a node's: its text is its status alone, as a proxy in front of a
    /// node may answer.
    pub fn is_without_words(&self) -> bool {
        matches!(self, Self::Status { status, message, code: None }
            if message.split(' ').next() == Some(status.to_string().as_str()))
    }

    /// Whether the node was given what was sent and may have acted on it, though no answer says so: none came back, or
    /// one that could not be read, or the node says this of its team's runtime.
    pub fn may_have_acted(&self) -> bool {
        match self {
            Self::NotConnected(_) | Self::Unopened(_) => false,
            Self::Unreachable(_) | Self::Unread(_) => true,
            Self::Status {
                status, message, ..
            } => RuntimeError {
                status: *status,
                message: message.clone(),
            }
            .may_have_acted(),
        }
    }
}

impl std::fmt::Display for PeerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Status {
                status, message, ..
            } => write!(f, "{message} ({status})"),
            Self::Unreachable(message)
            | Self::Unread(message)
            | Self::NotConnected(message)
            | Self::Unopened(message) => f.write_str(message),
        }
    }
}

/// What a node answered to a read of a team's view.
#[derive(Clone, Debug)]
pub enum ViewRead {
    /// The answer, and the tag the node gave it, when it gave one.
    Answer {
        answer: Box<FederatedView>,
        tag: Option<String>,
    },
    /// `304`: the answer the reader holds is still the one.
    Unchanged,
}

/// How a request for an org definition proves it may read it.
#[derive(Clone, Debug)]
pub enum DefinitionAccess {
    Signed(ReadAuth),
    InviteCode(String),
}

/// Other nodes, over the federation routes (`/fed/v1`). `node` is the other node's origin.
///
/// The decorator that times these calls (`TimedPeers` in `agency-adapters`) must forward every method, so a
/// method added here is added there too.
#[async_trait]
pub trait Peers: Send + Sync {
    /// Reads a team's view. `have` is the tag of the answer the reader holds (`FederatedView::tag`), sent only to a
    /// node that lists `viewUnchanged`: the node then answers `Unchanged` when it would answer with that.
    async fn get_view(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
        have: Option<&str>,
    ) -> Result<ViewRead, PeerError>;
    async fn get_usage(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<TokenUsage, PeerError>;
    /// The timelines of a team's agents, from the node it runs on (`routes::timelines`).
    async fn get_timelines(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Timelines, PeerError>;
    /// The events of a team's activity after a time, from the node it runs on (`routes::activity`).
    async fn get_activity(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Activity, PeerError>;
    /// The reader's own entries of a team's conversations, from the node it runs on.
    async fn get_conversations(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<agency_proto::conversation::ConversationFeed, PeerError>;
    /// The requests on a team's turn that the reader is in talk about, from the node it runs on.
    async fn get_requests_in_talk(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<RequestsInTalk, PeerError>;
    /// A team's delivery evaluation, from the node it runs on.
    async fn get_evaluation(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Evaluation, PeerError>;
    /// A team's effort by work type, from the node it runs on.
    async fn get_effort(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Effort, PeerError>;
    /// A team's tickets, from the node it runs on.
    async fn get_tickets(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Tickets, PeerError>;
    /// Another node's funding (`routes::funding`), by this account's signed read; parsed leniently, and checked by the
    /// caller (`funding_overview`).
    async fn get_funding(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<crate::funding_overview::PeerFunding, PeerError>;
    /// Which version of an org's definition another node holds (`routes::convergence`), by a member's signed read;
    /// parsed leniently, and checked by the caller (`convergence`).
    async fn get_convergence(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<crate::convergence::PeerConvergence, PeerError>;
    /// What another node says about itself (`routes::about`), by a member's signed read.
    async fn get_about(&self, node: &str, path: &str, auth: &ReadAuth) -> Result<About, PeerError>;
    async fn get_definition(
        &self,
        node: &str,
        path: &str,
        access: &DefinitionAccess,
    ) -> Result<SignedOrg, PeerError>;
    /// The versions of an org's definition after one, by a signed read of `path` (`routes::versions`).
    async fn get_versions(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<Versions, PeerError>;
    async fn post_envelope(
        &self,
        node: &str,
        path: &str,
        envelope: &Signed<Envelope>,
    ) -> Result<(), PeerError>;
    async fn post_definition(
        &self,
        node: &str,
        path: &str,
        doc: &SignedOrg,
    ) -> Result<(), PeerError>;
    /// Sends a version a unit's key signed to the root's node, which answers with it marked (agency#684), or, for a
    /// version of an agent's key that only the owner may sign (agency#2024), with the handle it holds it under.
    async fn post_unit_version(
        &self,
        node: &str,
        path: &str,
        doc: &SignedOrg,
    ) -> Result<RootAnswer, PeerError>;
    /// Sends a member's message to an agent to the team's node.
    async fn post_message(
        &self,
        node: &str,
        path: &str,
        message: &Signed<agency_proto::Message>,
    ) -> Result<(), PeerError>;
    /// Tells the addressee's team's node of an agent message: a POST with no body, signed as a read is.
    async fn post_agent_notice(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<(), PeerError>;
    /// Reads an agent message back from the node of the sender's team.
    async fn get_agent_message(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<agency_proto::agent_message::MessageFromAgent, PeerError>;
    /// Reads the copy of a team's agent messages from the team's node, for the org's root.
    async fn get_agent_message_copies(
        &self,
        node: &str,
        path: &str,
        auth: &ReadAuth,
    ) -> Result<crate::agent_messages::TeamCopies, PeerError>;
    /// Sends a device change to the root's node, which answers with the version it wrote, or holds it.
    async fn post_device_change(
        &self,
        node: &str,
        path: &str,
        change: &Signed<DeviceChange>,
    ) -> Result<RootAnswer, PeerError>;
    async fn post_join(
        &self,
        node: &str,
        path: &str,
        request: &Signed<JoinRequest>,
    ) -> Result<RootAnswer, PeerError>;
    /// Asks the root's node for a join it holds, by its handle: still pending, or the version that signed it.
    async fn get_join(&self, node: &str, path: &str) -> Result<RootAnswer, PeerError>;
}
