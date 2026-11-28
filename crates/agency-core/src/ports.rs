//! Ports: everything a use case needs from outside the domain. Adapters implement them.
use crate::clients_seen::ClientsSeen;
use crate::config::{DeliverySite, FundingConfig, HostedTeam, NodeConfig};
use crate::decisions::DecisionRecord;
use crate::delivery::DeliveryFacts;
use crate::devices::DeviceRequestRecord;
use crate::error::Result;
use crate::invites::InviteRecord;
use crate::outbox::Parcel;
use crate::peer_about::PeerAbout;
use crate::push::{Notice, PushError};
use crate::read_auth::ReadAuth;
use crate::views::Replica;
use crate::web_push::WebSubscription;
use agency_proto::about::About;
use agency_proto::activity::Activity;
use agency_proto::client::{PushToken, UsageWindow, VapidKey};
use agency_proto::clock::OffsetDateTime;
use agency_proto::effort::Effort;
use agency_proto::evaluation::Evaluation;
use agency_proto::observation::Observation;
use agency_proto::org::{SignedOrg, Versions};
use agency_proto::participant_metrics::ParticipantMetrics;
use agency_proto::prioritize::PriorityChoice;
use agency_proto::root_change::RootAnswer;
use agency_proto::runtime::RuntimeError;
use agency_proto::tickets::Tickets;
use agency_proto::view::FederatedView;
use agency_proto::{
    DeviceChange, Envelope, EnvelopeId, Id, JoinRequest, PublicKey, RuntimeDecision, Signed,
    TeamView, Timestamp, TokenUsage,
};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub trait Clock: Send + Sync {
    fn now(&self) -> OffsetDateTime;

    /// The node's time zone, as the offset from UTC now. The days of the delivery reports are its
    /// calendar days. UTC unless the clock knows better.
    fn utc_offset(&self) -> agency_proto::clock::UtcOffset {
        agency_proto::clock::UtcOffset::UTC
    }
}

pub trait Random: Send + Sync {
    /// 16 bytes from a cryptographically secure source.
    fn bytes16(&self) -> [u8; 16];
}

/// Serializes the writers of org definitions, invites, and applied envelopes (one writer each).
#[async_trait]
pub trait WriteLock: Send + Sync {
    /// Held until the returned guard is dropped.
    async fn lock(&self) -> Box<dyn Send + '_>;
}

pub trait ConfigStore {
    fn load_config(&self) -> Result<NodeConfig>;
    fn save_config(&self, config: &NodeConfig) -> Result<()>;
    /// Held, for this process and every other one on this data directory, until the guard is dropped: a writer of
    /// the configuration takes it before it reads the file and keeps it until it has written it back, so a change by
    /// another process (a command of the CLI, the node that serves) is neither lost nor overwritten. With `wait` it
    /// blocks until the holder lets go (a command of the CLI); without, it tries for a couple of seconds and answers
    /// `None` while another still holds it (the node that serves, which never stalls on a holder that is alive).
    fn lock_config(&self, wait: bool) -> Result<Option<Box<dyn Send>>>;
}

/// The root keys of the orgs this node is root of, kept apart from its account key: the account key
/// signs automated things (reads, join requests), a root key only org definition versions, which a
/// person makes. An adapter reads a secret only to sign, may ask for the owner's presence first, and
/// never lets it out. An org created before root keys were kept apart uses the account key as its root
/// until it is rotated (`orgs::rotate_root`).
/// The sequencer keys of the orgs this node is root of (agency#684): the key that marks a unit-signed version's place
/// in the chain. It is used unattended, so it never asks for presence and is kept apart from the root keys (never in
/// the root key's store or item): a mark proves a version's place, never its content.
/// A mark the root's node made (agency#684): which version, for which unit, and when this node made it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitMark {
    pub version: u64,
    pub unit: Id,
    pub at: String,
}

impl UnitMark {
    pub fn new(version: u64, unit: Id, at: String) -> Self {
        Self { version, unit, at }
    }
}

pub trait SequencerKeys: Send + Sync {
    /// Makes a new sequencer key for `org`, keeps it, and answers its public key.
    fn create(&self, org: &Id) -> std::result::Result<PublicKey, String>;
    /// Whether this node keeps the secret of `key` as a sequencer key of `org`.
    fn holds(&self, org: &Id, key: &PublicKey) -> bool;
    /// Signs `message` with `key`, a sequencer key of `org` kept here, without asking anyone.
    fn sign(
        &self,
        org: &Id,
        key: &PublicKey,
        message: &[u8],
    ) -> std::result::Result<String, String>;
}

pub trait RootKeys: Send + Sync {
    /// Makes a new root key for `org`, keeps it, and answers its public key.
    fn create(&self, org: &Id) -> std::result::Result<PublicKey, String>;
    /// Whether this node keeps the secret of `key` as a root key of `org`. Never asks for presence.
    fn holds(&self, org: &Id, key: &PublicKey) -> bool;
    /// Whether the key may be here: `holds`, or a store that cannot say right now (a locked keychain). Only
    /// for knowing that this node is the root; anything that acts on the key being here uses `holds`.
    fn may_hold(&self, org: &Id, key: &PublicKey) -> bool {
        self.holds(org, key)
    }
    /// Signs `message` with `key`, a root key of `org` kept here. `purpose` says what it signs, for a
    /// presence prompt. Refused when the owner does not confirm, or the key is not kept here.
    fn sign(
        &self,
        org: &Id,
        key: &PublicKey,
        message: &[u8],
        purpose: &str,
    ) -> std::result::Result<String, String>;
    /// Forgets a root key of `org` that no version will be signed with again.
    fn forget(&self, org: &Id, key: &PublicKey) -> std::result::Result<(), String>;
    /// Whether signing asks for the owner's presence (a keychain). A root's node then never signs because
    /// someone else asked: it holds the change for `agency root-sign`.
    fn needs_presence(&self) -> bool {
        false
    }
    /// Asks for presence once, saying `purpose`, then hands `work` a signer for that one run: several
    /// versions in a row, one press. The secret is held in memory for the run only.
    fn with_signer(
        &self,
        org: &Id,
        key: &PublicKey,
        purpose: &str,
        work: &mut dyn FnMut(&RootSigner) -> std::result::Result<(), String>,
    ) -> std::result::Result<(), String> {
        let signer = |message: &[u8]| self.sign(org, key, message, purpose);
        work(&signer)
    }
    /// Whether a key made here cannot be copied out (a keychain), so that an org must have a recovery key
    /// before its root moves here: without one, losing this machine would lose the org.
    fn needs_recovery(&self) -> bool {
        false
    }
}

/// Signs one message with a root key, within `RootKeys::with_signer`.
pub type RootSigner<'a> = dyn Fn(&[u8]) -> std::result::Result<String, String> + 'a;

/// Root changes held for the owner, by their handle, and the joins this node asked for that wait for
/// another org's owner (`pending_root`).
pub trait PendingRootStore {
    fn put_pending_root(&self, change: &crate::pending_root::PendingRootChange) -> Result<()>;
    fn pending_roots(&self) -> Vec<crate::pending_root::PendingRootChange>;
    fn remove_pending_root(&self, id: &str) -> Result<()>;
    fn put_waiting_join(&self, join: &crate::pending_root::WaitingJoin) -> Result<()>;
    fn waiting_joins(&self) -> Vec<crate::pending_root::WaitingJoin>;
    fn remove_waiting_join(&self, org: &Id) -> Result<()>;
}

pub trait OrgStore {
    fn load_org(&self, org: &Id) -> Option<SignedOrg>;
    /// Replaces the current definition and keeps the previous versions as history. A version is kept once: a
    /// version whose number is kept already with other content is refused (`Conflict`) and nothing of it is
    /// written, whoever writes it, so two writers that read the same version never both have their next one taken.
    fn save_org(&self, doc: &SignedOrg) -> Result<()>;
    /// Holds the writing of `org`'s versions, for this process and every other one on this data directory, until
    /// the guard is dropped: a writer takes it before it reads the current version and keeps it until the next
    /// is saved. With `wait` it blocks the thread until the holder lets go (a command of the CLI, which then waits
    /// for another one); without, it tries for about two seconds and answers `None` while another still holds it
    /// (the node that serves, which never blocks a request for long on a command that may wait at a presence prompt). A function under it never takes it
    /// again (it does not call `amend`). On a file system that keeps no file locks it is given without one, and
    /// `save_org` alone keeps a version once.
    fn lock_versions(&self, org: &Id, wait: bool) -> Result<Option<Box<dyn Send>>>;
    /// The units of `org` whose keys this node, the org's root, marks no version of for now (`agency unit-key
    /// suspend`): this node's own choice, kept apart from the definition, until the root removes the delegation.
    fn suspended_unit_keys(&self, org: &Id) -> Vec<Id>;
    /// The marks this node, the org's root, made of versions a unit's key signed, in the last day or so: what the rates
    /// of the mark path count. Empty when there is none, or when the index cannot be read.
    fn unit_marks(&self, org: &Id) -> Vec<UnitMark>;
    /// Adds `mark` to the index of `org`'s marks, and drops the ones made before `since`.
    fn add_unit_mark(&self, org: &Id, mark: &UnitMark, since: &str) -> Result<()>;
    /// Suspends the key of `unit` of `org` here, or lets it be marked again.
    fn set_unit_key_suspended(&self, org: &Id, unit: &Id, is_suspended: bool) -> Result<()>;
    fn orgs(&self) -> Vec<SignedOrg>;
    /// One version of an org's definition, from the history this node kept.
    fn load_org_version(&self, org: &Id, version: u64) -> Option<SignedOrg>;
    /// Notes when this node took a version that starts a recovery, by its own clock.
    fn note_recovery_start(&self, org: &Id, version: u64, at: &str) -> Result<()>;
    /// When this node took the version `version` of `org` that starts a recovery, if it did.
    fn recovery_started(&self, org: &Id, version: u64) -> Option<String>;
}

/// Invites, keyed by the SHA-256 of their code. The code itself is never stored.
pub trait InviteStore {
    fn load_invite(&self, digest: &str) -> Option<InviteRecord>;
    fn save_invite(&self, digest: &str, record: &InviteRecord) -> Result<()>;
}

/// Seat claim links, keyed by the SHA-256 of their secret code. The seat index lets a newer link replace
/// the older open link without keeping the code itself.
pub trait ClaimStore {
    /// The claim link kept under `digest` (the SHA-256 of its code).
    fn load_claim(&self, digest: &str) -> Option<crate::claims::ClaimRecord>;
    /// Every claim link, with the digest it is kept under.
    fn claims(&self) -> Vec<(String, crate::claims::ClaimRecord)>;
    fn claim_for_seat(&self, org: &Id, seat: &Id) -> Option<String>;
    fn save_claim(&self, digest: &str, record: &crate::claims::ClaimRecord) -> Result<()>;
    fn remove_claim(&self, digest: &str) -> Result<()>;
    fn save_claim_for_seat(&self, org: &Id, seat: &Id, digest: &str) -> Result<()>;
    /// Drops the open claim link of `seat` and the index entry that names it. Nothing to drop is not an error.
    fn remove_claim_for_seat(&self, org: &Id, seat: &Id) -> Result<()>;
}

/// The messages to agents a team's node took, and its teams' conversations (`conversations`).
pub trait ConversationStore {
    /// Whether a message with this id was taken. An id is kept for a message's replay window only
    /// (`message::REPLAY_WINDOW_SECONDS`): a copy after it is refused as expired before this is asked.
    fn is_message_taken(&self, id: &EnvelopeId) -> bool;
    fn record_message_taken(&self, id: &EnvelopeId, at: &str) -> Result<()>;
    /// Lets an id go again: a message reserved for the runtime that it could not take now is tried anew.
    fn forget_message_taken(&self, id: &EnvelopeId) -> Result<()>;
    /// A team's conversations, oldest first.
    fn conversation(&self, org: &Id, team: &Id) -> Vec<crate::conversations::ConversationRecord>;
    fn save_conversation(
        &self,
        org: &Id,
        team: &Id,
        records: &[crate::conversations::ConversationRecord],
    ) -> Result<()>;
    /// What is kept of a team's conversations beside its entries; the default when nothing is.
    fn conversation_marks(&self, org: &Id, team: &Id) -> crate::conversations::ConversationMarks;
    fn save_conversation_marks(
        &self,
        org: &Id,
        team: &Id,
        marks: &crate::conversations::ConversationMarks,
    ) -> Result<()>;
}

/// The envelopes already applied, for replay protection.
pub trait AppliedLog {
    fn is_applied(&self, id: &EnvelopeId) -> bool;
    fn record_applied(&self, id: &EnvelopeId, at: &str) -> Result<()>;
    /// The `at` of the last `prioritize` applied to `target` of a team, if its record is still kept.
    fn last_prioritized(&self, org: &Id, team: &Id, target: &str) -> Option<String>;
    /// Records that a `prioritize` made at `at` was applied to `target` of a team, at `now`. The records of
    /// decisions made so long before `now` that an envelope of that age is refused as expired are dropped.
    fn record_prioritized(
        &self,
        org: &Id,
        team: &Id,
        target: &str,
        at: &str,
        now: &str,
    ) -> Result<()>;
}

pub trait OutboxStore {
    fn put_parcel(&self, parcel: &Parcel) -> Result<()>;
    fn pending_parcels(&self) -> Vec<Parcel>;
    fn remove_parcel(&self, id: &str) -> Result<()>;
    /// Moves a parcel the receiver refused out of the outbox, keeping it for people to read.
    fn refuse_parcel(&self, parcel: &Parcel) -> Result<()>;
    /// Parcels the receiver refused.
    fn refused_parcels(&self) -> Vec<Parcel>;
}

/// The decisions this node's account made, oldest first in storage.
pub trait DecisionLogStore {
    fn append_decision(&self, record: &DecisionRecord) -> Result<()>;
    /// At most `limit` records, newest first.
    fn recent_decisions(&self, limit: usize) -> Vec<DecisionRecord>;
    /// Replaces the record with the same id, if the log still has it.
    fn replace_decision(&self, record: &DecisionRecord) -> Result<()>;
}

/// Tells the task that delivers the outbox that a parcel is waiting, so that it does not wait for its
/// next round.
pub trait OutboxBell: Send + Sync {
    fn ring(&self);
}

/// Devices waiting to be added, newest last.
pub trait DeviceRequestStore {
    fn device_requests(&self) -> Vec<DeviceRequestRecord>;
    fn save_device_requests(&self, requests: &[DeviceRequestRecord]) -> Result<()>;
}

/// The owner's registered APNs device tokens, and the requests already notified.
pub trait PushStore {
    fn push_tokens(&self) -> Vec<PushToken>;
    fn save_push_tokens(&self, tokens: &[PushToken]) -> Result<()>;
    /// Keys (`org/team/request`) of requests already notified, oldest first. `None` until the first pass.
    fn notified(&self) -> Option<Vec<String>>;
    fn save_notified(&self, keys: &[String]) -> Result<()>;
    /// What the iPhones were last woken for: the requests that waited for the owner then, and when. `None`
    /// until the first pass has recorded it.
    fn desk_refresh(&self) -> Option<crate::push::DeskRefresh>;
    fn save_desk_refresh(&self, state: &crate::push::DeskRefresh) -> Result<()>;
    /// The destinations that failed to take a notice and are to be sent it again (docs/protocol.md, "Push notifications"),
    /// oldest first.
    fn push_retries(&self) -> Vec<crate::push_retries::Retry>;
    fn save_push_retries(&self, retries: &[crate::push_retries::Retry]) -> Result<()>;
    /// The owner's registered Web Push subscriptions, oldest first.
    fn web_subscriptions(&self) -> Vec<WebSubscription>;
    fn save_web_subscriptions(&self, subscriptions: &[WebSubscription]) -> Result<()>;
}

/// The numbers of the outcome analysis: business data, kept only on this node, appended and never
/// rewritten (see "Outcomes" in docs/protocol.md).
pub trait OutcomeStore {
    /// Every observation of the org, oldest first (in the order they were appended).
    fn observations(&self, org: &Id) -> Vec<Observation>;
    /// Appends one observation. The caller holds the node's write lock.
    fn append_observation(&self, org: &Id, observation: &Observation) -> Result<()>;
}

/// When the node first saw an epic that a team's plan aims at a KPI finished. A team's view keeps a finished
/// epic only for a limited time, and a reading looks 90 days past the ship day, so the node keeps the day
/// itself (see "Readings" in docs/protocol.md).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShipRecord {
    pub team: Id,
    /// The epic's item reference.
    pub epic: String,
    pub shipped_at: Timestamp,
}

/// The ship days of an org's epics, on this node only, appended and never rewritten.
pub trait ShipLedger {
    /// Every record of the org, in the order they were appended. An epic can have more than one when two
    /// passes saw it at once: the first is the one that counts.
    fn ships(&self, org: &Id) -> Vec<ShipRecord>;
    /// Appends one record.
    fn append_ship(&self, org: &Id, record: &ShipRecord) -> Result<()>;
}

/// What this node has read of the other nodes of an org, by the node's origin (`peer_about`).
pub trait AboutStore {
    fn peer_abouts(&self, org: &Id) -> BTreeMap<String, PeerAbout>;
    fn save_peer_abouts(&self, org: &Id, abouts: &BTreeMap<String, PeerAbout>) -> Result<()>;
}

/// The accounts this node has taken a read from that names it (`read_auth`), kept in the data directory so that a
/// restart does not forget them: once an account's node signs reads that way, this node takes no read that
/// names no node from it.
pub trait BoundReaderStore {
    /// The accounts: none when nothing was ever kept, and an error when something is kept that cannot be read,
    /// which is not the same and must never be written over.
    fn bound_readers(&self) -> Result<BTreeSet<Id>>;
    /// Keeps exactly these accounts.
    fn save_bound_readers(&self, accounts: &BTreeSet<Id>) -> Result<()>;
}

/// The guests of this node, by sign-in email (`guests`), kept in its data directory.
pub trait GuestStore {
    fn guest(&self, email: &str) -> Option<crate::guests::Guest>;
    fn put_guest(&self, guest: &crate::guests::Guest) -> Result<()>;
    fn remove_guest(&self, email: &str) -> Result<()>;
    /// Every guest record this node keeps.
    fn guests(&self) -> Vec<crate::guests::Guest>;
    /// The keys of the requests a guest was told of, like `notified` for the owner; `None` before its first pass.
    fn guest_notified(&self, guest: &agency_proto::client::GuestRef) -> Option<Vec<String>>;
    fn save_guest_notified(
        &self,
        guest: &agency_proto::client::GuestRef,
        keys: &[String],
    ) -> Result<()>;
    /// Drops the list of requests a guest was told of. Nothing to drop is not an error.
    fn remove_guest_notified(&self, guest: &agency_proto::client::GuestRef) -> Result<()>;
}

/// The app releases the node has seen (`clients_seen`), kept in its data directory.
pub trait ClientsSeenStore {
    fn clients_seen(&self) -> ClientsSeen;
    fn save_clients_seen(&self, seen: &ClientsSeen) -> Result<()>;
}

pub trait ReplicaStore {
    fn load_replica(&self, org: &Id, team: &Id) -> Option<Replica>;
    fn save_replica(&self, org: &Id, team: &Id, replica: &Replica) -> Result<()>;
    /// Removes a team's replica. A replica that is not there is not an error.
    fn delete_replica(&self, org: &Id, team: &Id) -> Result<()>;
}

/// The origins this node has been configured with (`url`), so that a team's place that names any of them is this
/// node, however the node was reached when a version of the org was made.
pub trait OwnOriginStore {
    /// As `agency_proto::client::home_node_origin` writes them, the oldest first. A file that is not there is no
    /// origins; one that is there and cannot be read or parsed is an error, so that nothing writes over it.
    fn own_origins(&self) -> Result<Vec<String>>;
    fn save_own_origins(&self, origins: &[String]) -> Result<()>;
}

pub trait Store:
    ConfigStore
    + OrgStore
    + PendingRootStore
    + InviteStore
    + ClaimStore
    + AppliedLog
    + ConversationStore
    + OutboxStore
    + ReplicaStore
    + DecisionLogStore
    + DeviceRequestStore
    + PushStore
    + OutcomeStore
    + ShipLedger
    + AboutStore
    + BoundReaderStore
    + ClientsSeenStore
    + OwnOriginStore
    + GuestStore
    + Send
    + Sync
{
}

impl<
        T: ConfigStore
            + OrgStore
            + PendingRootStore
            + InviteStore
            + ClaimStore
            + AppliedLog
            + ConversationStore
            + OutboxStore
            + ReplicaStore
            + DecisionLogStore
            + DeviceRequestStore
            + PushStore
            + OutcomeStore
            + ShipLedger
            + AboutStore
            + BoundReaderStore
            + ClientsSeenStore
            + OwnOriginStore
            + GuestStore
            + Send
            + Sync,
    > Store for T
{
}

/// Why another node did not accept a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PeerError {
    /// The node answered with this HTTP status.
    Status { status: u16, message: String },
    /// The node could not be reached, or its answer could not be read.
    Unreachable(String),
}

impl std::fmt::Display for PeerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Status { status, message } => write!(f, "{message} ({status})"),
            Self::Unreachable(message) => f.write_str(message),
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
    /// Sends a version a unit's key signed to the root's node, which answers with it marked (agency#684).
    async fn post_unit_version(
        &self,
        node: &str,
        path: &str,
        doc: &SignedOrg,
    ) -> Result<SignedOrg, PeerError>;
    /// Sends a member's message to an agent to the team's node.
    async fn post_message(
        &self,
        node: &str,
        path: &str,
        message: &Signed<agency_proto::Message>,
    ) -> Result<(), PeerError>;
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

/// The runtimes of the teams this node hosts (agency-runtime/1).
///
/// The decorator that times these calls (`TimedRuntime` in `agency-adapters`) must forward every method,
/// those with a default body too, or the node would run the default instead of the adapter.
#[async_trait]
pub trait TeamRuntime: Send + Sync {
    async fn view(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError>;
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
}

/// Why a team's delivery facts could not be read. The text is plain, and holds no secret and no address:
/// it goes to clients.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeliveryError(pub String);

/// Reads the facts a team's delivery numbers are worked out from (GitHub, through the machine's `gh`).
#[async_trait]
pub trait DeliverySource: Send + Sync {
    /// The pull requests of the repositories `site` names, on the host it names, merged since `since`,
    /// and the runs of CI on their default branches from about then on, enough to tell what state each
    /// branch was in at `since`.
    async fn facts(
        &self,
        site: &DeliverySite,
        since: OffsetDateTime,
    ) -> Result<DeliveryFacts, DeliveryError>;

    /// `facts`, waiting at most `wait` for a read that has to be made: a source that keeps what it read answers
    /// from that, as old as it is (`DeliveryFacts::read_at`), and goes on reading in the background; when nothing
    /// is kept it fails with [`STILL_BEING_READ`] after `wait`, and the read goes on for the next question. A
    /// source that keeps nothing waits for the read, as `facts` does.
    async fn facts_within(
        &self,
        site: &DeliverySite,
        since: OffsetDateTime,
        wait: std::time::Duration,
    ) -> Result<DeliveryFacts, DeliveryError> {
        let _ = wait;
        self.facts(site, since).await
    }
}

/// Why a read of GitHub that is still under way failed: nothing is wrong, the numbers are not there yet.
pub const STILL_BEING_READ: &str =
    "the numbers are still being read from GitHub; ask again in a moment";

/// Reads how much of a funding source has been used.
pub trait FundingSource: Send + Sync {
    /// The windows that could be read and when; nothing when the usage is unknown.
    fn usage(&self, source: &FundingConfig) -> (Vec<UsageWindow>, Option<Timestamp>);
}

/// The node's log. A caller passes a finished sentence, never a token, an endpoint, a request body or a query.
pub trait Journal: Send + Sync {
    fn info(&self, event: &str, line: &str);
    /// A line for the owner to act on; a journal that has no levels writes it as `info`.
    fn warn(&self, event: &str, line: &str) {
        self.info(event, line);
    }
}

/// Sends a notification to one of the owner's devices: an iPhone through APNs, a browser through its push
/// service. Without a configured key, it sends nothing.
///
/// The decorator that times these sends (`TimedNotifier` in `agency-adapters`) must forward every method,
/// those with a default body too, or the node would run the default instead of the adapter.
#[async_trait]
pub trait Notifier: Send + Sync {
    async fn send(&self, token: &PushToken, notice: &Notice) -> Result<(), PushError>;

    /// The node's VAPID key when Web Push is set up; a node without it has no browser subscriptions.
    fn web_push_key(&self) -> Option<VapidKey> {
        None
    }

    /// Wakes the app on one device so that it reads the owner's desk: a push with no alert and nothing of the
    /// desk in it. A notifier that cannot (no key, or a browser's service) does nothing.
    async fn send_desk_changed(&self, _token: &PushToken) -> Result<(), PushError> {
        Ok(())
    }

    /// Whether the keys of a browser's subscription can be sent to; the reason when they cannot.
    fn web_push_check_keys(&self, _p256dh: &str, _auth: &str) -> Result<(), String> {
        Ok(())
    }

    /// Sends a notification to each of some browsers' subscriptions, the answers in the order of the subscriptions. The
    /// default sends one after another; an adapter that can send to several at once (a push service that is slow must
    /// not hold the others, nor the iPhone's notice) does.
    async fn send_web_many(
        &self,
        subscriptions: &[WebSubscription],
        notice: &Notice,
    ) -> Vec<Result<(), PushError>> {
        let mut answers = Vec::with_capacity(subscriptions.len());
        for subscription in subscriptions {
            answers.push(self.send_web(subscription, notice).await);
        }
        answers
    }

    /// Sends a notification to a browser's subscription.
    async fn send_web(
        &self,
        _subscription: &WebSubscription,
        _notice: &Notice,
    ) -> Result<(), PushError> {
        Err(PushError::Failed("Web Push is not set up".to_owned()))
    }
}
