//! What a node keeps on its disk: one trait per kind of record, and `Store`, which is all of them.
use super::{ConfigStore, SuspendedKey, UnitMark};
use crate::clients_seen::ClientsSeen;
use crate::decisions::DecisionRecord;
use crate::device_clients::DeviceClients;
use crate::devices::DeviceRequestRecord;
use crate::error::Result;
use crate::invites::InviteRecord;
use crate::outbox::Parcel;
use crate::peer_about::PeerAbout;
use crate::releases::ReleaseBook;
use crate::timeline::TimelineRecord;
use crate::views::Replica;
use crate::web_push::WebSubscription;
use agency_proto::applied_decisions::AppliedDecision;
use agency_proto::client::PushToken;
use agency_proto::observation::Observation;
use agency_proto::org::SignedOrg;
use agency_proto::{EnvelopeId, Id, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Root changes held for the owner, by their handle, and the joins this node asked for that wait for
/// another org's owner (`pending_root`).
pub trait PendingRootStore {
    fn put_pending_root(&self, change: &crate::pending_root::PendingRootChange) -> Result<()>;
    /// Every root change held, or an error when the folder or a file in it cannot be read: nothing is left out silently.
    fn pending_roots(&self) -> Result<Vec<crate::pending_root::PendingRootChange>>;
    fn remove_pending_root(&self, id: &str) -> Result<()>;
    fn put_waiting_join(&self, join: &crate::pending_root::WaitingJoin) -> Result<()>;
    /// Every join that waits, or an error when the folder or a file in it cannot be read.
    fn waiting_joins(&self) -> Result<Vec<crate::pending_root::WaitingJoin>>;
    fn remove_waiting_join(&self, org: &Id) -> Result<()>;
    /// The approvals of drafts this node spent (`draft_approvals`), by their `once`. No file is none spent; one that
    /// cannot be read or parsed is an error, so that no approval passes for one not spent.
    fn draft_approvals(
        &self,
    ) -> Result<BTreeMap<String, crate::draft_approvals::SpentDraftApproval>>;
    fn save_draft_approvals(
        &self,
        spent: &BTreeMap<String, crate::draft_approvals::SpentDraftApproval>,
    ) -> Result<()>;
}

pub trait OrgStore {
    /// The current definition of `org`: none when the node keeps none, and an error naming the file when the one it
    /// keeps cannot be read, so that an org whose definition cannot be read is never taken for one the node is not in.
    fn load_org(&self, org: &Id) -> Result<Option<SignedOrg>>;
    /// `load_org`, shared rather than copied, for what runs at every read of a team (agency#1082): a store that keeps
    /// the definition parsed hands out the copy it keeps.
    fn load_org_shared(&self, org: &Id) -> Result<Option<std::sync::Arc<SignedOrg>>> {
        Ok(self.load_org(org)?.map(std::sync::Arc::new))
    }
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
    /// The unit keys of `org` that this node, the org's root, marks no version of for now (`agency
    /// unit-key-suspend`): this node's own choice, kept apart from the definition, until it is lifted. An error when
    /// the file cannot be read: the choice is never taken for none.
    fn suspended_unit_keys(&self, org: &Id) -> Result<Vec<SuspendedKey>>;
    /// The marks this node, the org's root, made of versions a unit's key signed, in the last day or so: what the rates
    /// of the mark path count. Empty when there is none; an error when the index is there and cannot be read.
    fn unit_marks(&self, org: &Id) -> Result<Vec<UnitMark>>;
    /// Adds `mark` to the index of `org`'s marks, and drops the ones made before `since`.
    fn add_unit_mark(&self, org: &Id, mark: &UnitMark, since: &str) -> Result<()>;
    /// Keeps the suspension `key` of a unit's key of `org` here, or drops exactly that one.
    fn set_unit_key_suspended(
        &self,
        org: &Id,
        key: &SuspendedKey,
        is_suspended: bool,
    ) -> Result<()>;
    /// Moves `org`'s definition, the history of its versions, its recovery notes and its unit marks into the archive
    /// `name`, and drops its units' suspensions: the node then no longer has the org. Answers where the archive is. The
    /// definition moves last, so a failure on the way leaves the org in place, and a second run moves what is left.
    fn archive_org(&self, org: &Id, name: &str) -> Result<String>;
    /// Every org of the node, or an error when the orgs cannot all be read: nothing is left out silently. A node with
    /// no orgs yet has none.
    fn read_orgs(&self) -> Result<Vec<SignedOrg>>;
    /// One version of an org's definition, from the history this node kept: `None` when this node kept none, an error
    /// when it kept one and cannot read it.
    fn load_org_version(&self, org: &Id, version: u64) -> Result<Option<SignedOrg>>;
    /// Notes when this node took version `version` of `org`, by its own clock. A note already there is kept, so the
    /// note says when the version was first taken.
    fn note_version_taken(&self, org: &Id, version: u64, at: &str) -> Result<()>;
    /// When this node took version `version` of `org`: `None` when it kept no note, an error when it kept one and
    /// cannot read it.
    fn version_taken(&self, org: &Id, version: u64) -> Result<Option<String>>;
    /// Notes when this node took a version that starts a recovery, by its own clock.
    fn note_recovery_start(&self, org: &Id, version: u64, at: &str) -> Result<()>;
    /// When this node took the version `version` of `org` that starts a recovery, if it did.
    fn recovery_started(&self, org: &Id, version: u64) -> Result<Option<String>>;
}

/// Invites, keyed by the SHA-256 of their code. The code itself is never stored.
pub trait InviteStore {
    /// The invite kept under `digest`: none when there is no such file, an error naming the file when there is one and
    /// it cannot be read.
    fn load_invite(&self, digest: &str) -> Result<Option<InviteRecord>>;
    fn save_invite(&self, digest: &str, record: &InviteRecord) -> Result<()>;
    /// Every invite, with the digest it is kept under, or an error when the folder or a file in it cannot be read.
    fn invites(&self) -> Result<Vec<(String, InviteRecord)>>;
}

/// Seat claim links, keyed by the SHA-256 of their secret code. A seat's links are found by reading all of them: a
/// newer link replaces the older ones of the seat, and no index of links by seat is kept.
pub trait ClaimStore {
    /// The claim link kept under `digest` (the SHA-256 of its code): none when there is not one, an error when the
    /// file is there and cannot be read.
    fn load_claim(&self, digest: &str) -> Result<Option<crate::claims::ClaimRecord>>;
    /// Every claim link, with the digest it is kept under, or an error when the folder or a file in it cannot be read:
    /// a link that cannot be read is never left out of the answer.
    fn claims(&self) -> Result<Vec<(String, crate::claims::ClaimRecord)>>;
    fn save_claim(&self, digest: &str, record: &crate::claims::ClaimRecord) -> Result<()>;
    fn remove_claim(&self, digest: &str) -> Result<()>;
}

/// How far a message is whose id is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakenMessage {
    /// Its id has the mark: it is being handed to the runtime, or its hand-over was cut short.
    InHand,
    /// The runtime took it or refused it for good, or a release that wrote no marks took it.
    Settled,
}

/// The messages to agents a team's node took, its teams' conversations (`conversations`), and the agent messages it
/// sent and took (`agent_messages`).
pub trait ConversationStore {
    /// Whether a message with this id was taken. An id is kept for a message's replay window only
    /// (`message::REPLAY_WINDOW_SECONDS`): a copy after it is refused as expired before this is asked.
    /// Whether the id was taken. A record that is there and cannot be read is an error, never "not taken".
    fn is_message_taken(&self, id: &EnvelopeId) -> Result<bool>;
    fn record_message_taken(&self, id: &EnvelopeId, at: &str) -> Result<()>;
    /// Takes the id with a mark beside it, in one write: the message is being handed to the runtime.
    fn record_message_in_hand(&self, id: &EnvelopeId, at: &str) -> Result<()>;
    /// How far the message with this id is, none when the id is not taken: one answer from one read, since a hand-over
    /// may end between two.
    fn message_taken(&self, id: &EnvelopeId) -> Result<Option<TakenMessage>>;
    /// Takes the mark away and keeps the id: the runtime took the message, or refused it for good.
    fn settle_message_in_hand(&self, id: &EnvelopeId) -> Result<()>;
    /// Lets an id go again: a message reserved for the runtime that it could not take now is tried anew.
    fn forget_message_taken(&self, id: &EnvelopeId) -> Result<()>;
    /// A team's conversations, oldest first; none when the node keeps none. A file that is there and cannot be read or
    /// parsed is an error that names it, never an empty list: what reads it answers with the error, and what writes
    /// back what it read never writes over it.
    fn conversation(
        &self,
        org: &Id,
        team: &Id,
    ) -> Result<Vec<crate::conversations::ConversationRecord>>;
    fn save_conversation(
        &self,
        org: &Id,
        team: &Id,
        records: &[crate::conversations::ConversationRecord],
    ) -> Result<()>;
    /// The account's read marks, and when the node began keeping them; `None` before it has (`begin_reads`). A file that
    /// is there and cannot be read or parsed is an error that names it, never `None`, so that nothing writes over it.
    fn conversation_reads(&self) -> Result<Option<crate::conversations::ConversationReads>>;
    fn save_conversation_reads(
        &self,
        reads: &crate::conversations::ConversationReads,
    ) -> Result<()>;
    /// What is kept of a team's conversations beside its entries; the default when nothing is, and an error when the file
    /// is there and cannot be read.
    fn conversation_marks(
        &self,
        org: &Id,
        team: &Id,
    ) -> Result<crate::conversations::ConversationMarks>;
    fn save_conversation_marks(
        &self,
        org: &Id,
        team: &Id,
        marks: &crate::conversations::ConversationMarks,
    ) -> Result<()>;
    /// The agent messages the agents of this node's teams wrote in `org`, oldest first; an error when the file is there
    /// and cannot be read.
    fn agent_messages_sent(&self, org: &Id) -> Result<Vec<crate::agent_messages::SentRecord>>;
    fn save_agent_messages_sent(
        &self,
        org: &Id,
        records: &[crate::agent_messages::SentRecord],
    ) -> Result<()>;
    /// The agent messages this node took for `team`, oldest first; an error when the file is there and cannot be read.
    fn agent_messages_taken(
        &self,
        org: &Id,
        team: &Id,
    ) -> Result<Vec<crate::agent_messages::TakenRecord>>;
    fn save_agent_messages_taken(
        &self,
        org: &Id,
        team: &Id,
        records: &[crate::agent_messages::TakenRecord],
    ) -> Result<()>;
    /// The copy of the agent messages this node's teams' agents wrote and took in `org`, oldest first; an error when the
    /// file is there and cannot be read.
    fn agent_message_copies(&self, org: &Id) -> Result<Vec<crate::agent_messages::CopiedMessage>>;
    fn save_agent_message_copies(
        &self,
        org: &Id,
        copies: &[crate::agent_messages::CopiedMessage],
    ) -> Result<()>;
    /// How many copies of each team the cap dropped before their 7 days, by day; an error when the file is there and
    /// cannot be read.
    fn agent_message_copies_dropped(
        &self,
        org: &Id,
    ) -> Result<Vec<crate::agent_messages::DroppedCopies>>;
    fn save_agent_message_copies_dropped(
        &self,
        org: &Id,
        tally: &[crate::agent_messages::DroppedCopies],
    ) -> Result<()>;
}

/// How far an envelope is whose id is recorded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TakenEnvelope {
    /// It was applied to its end, or by a release that wrote no marks.
    Applied,
    /// It is being applied.
    InHand,
    /// The node stopped while it applied it, or the runtime refused it after a call that may have acted: nobody can know
    /// whether it took effect. `since` is when the runtime was first handed it.
    CutShort { since: String },
    /// The runtime was handed it and gave no answer that says how that ended, and it waits for its next try. `since` is
    /// when the runtime was first handed it.
    Unanswered { since: String },
}

/// The envelopes already applied, for replay protection.
pub trait AppliedLog {
    /// Whether the envelope was applied. A record that is there and cannot be read is an error, never "not applied", and
    /// is not written over by the records that follow.
    fn is_applied(&self, id: &EnvelopeId) -> Result<bool>;
    /// Records the id with a mark beside it, in one write: the envelope is being applied. An earlier mark's `since` stays.
    /// `document` is the digest of the whole signed envelope, which this node has verified.
    fn record_applying(&self, id: &EnvelopeId, document: &str, at: &str) -> Result<()>;
    /// `envelope_taken`, when the envelope recorded with this id is the very document whose digest is given.
    fn document_taken(&self, id: &EnvelopeId, document: &str) -> Result<Option<TakenEnvelope>>;
    /// How far the envelope with this id is, none when the id is not recorded: one answer from one read, since another
    /// process may write between two.
    fn envelope_taken(&self, id: &EnvelopeId) -> Result<Option<TakenEnvelope>>;
    /// Takes the mark away and records the id: the envelope was applied.
    fn settle_applying(&self, id: &EnvelopeId) -> Result<()>;
    /// Turns each mark of an envelope that is being applied, but those `is_in_hand` names, into `TakenEnvelope::CutShort`:
    /// whoever was applying it is gone.
    fn cut_short_applying(&self, is_in_hand: &dyn Fn(&str) -> bool) -> Result<()>;
    /// Turns the envelope's mark into `TakenEnvelope::CutShort`.
    fn cut_short(&self, id: &EnvelopeId) -> Result<()>;
    /// Turns the envelope's mark into `TakenEnvelope::Unanswered`.
    fn leave_unanswered(&self, id: &EnvelopeId) -> Result<()>;
    /// Lets the id go: a copy of the envelope is taken as a first one again. For a decision whose effect failed in a way
    /// its sender should retry.
    fn forget_applied(&self, id: &EnvelopeId) -> Result<()>;
    /// The `at` of the last `prioritize` applied to `target` of a team, if its record is still kept.
    /// A record that is there and cannot be read is an error, never "none", and is not written over by
    /// `record_prioritized`.
    fn last_prioritized(&self, org: &Id, team: &Id, target: &str) -> Result<Option<String>>;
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
    /// The `at` of the last decision of `op` (`setStatus` or `assign`) applied to `target` of a team, if its
    /// record is still kept. A record that is there and cannot be read is an error, as for `last_prioritized`.
    fn last_task_change(
        &self,
        org: &Id,
        team: &Id,
        op: &str,
        target: &str,
    ) -> Result<Option<String>>;
    /// Records that a decision of `op` made at `at` was applied to `target` of a team, at `now`, dropping old
    /// records as `record_prioritized` does.
    fn record_task_change(
        &self,
        org: &Id,
        team: &Id,
        op: &str,
        target: &str,
        at: &str,
        now: &str,
    ) -> Result<()>;
}

pub trait OutboxStore {
    fn put_parcel(&self, parcel: &Parcel) -> Result<()>;
    /// Every parcel in the outbox, or an error when the folder or a file in it cannot be read.
    fn pending_parcels(&self) -> Result<Vec<Parcel>>;
    fn remove_parcel(&self, id: &str) -> Result<()>;
    /// Moves a parcel the receiver refused out of the outbox, keeping it for people to read.
    fn refuse_parcel(&self, parcel: &Parcel) -> Result<()>;
    /// Parcels the receiver refused, or an error when the folder or a file in it cannot be read.
    fn refused_parcels(&self) -> Result<Vec<Parcel>>;
    /// Deletes the refused parcels that were refused more than `keep_days` days before `now`, and nothing else: not the
    /// outbox, not a file in the refused folder that is not a parcel. Every one is tried; the first that could not be
    /// deleted is the error.
    fn prune_refused(&self, keep_days: u32, now: &str) -> Result<()>;
}

/// The lasting record of the decisions this node applied to the teams it runs (`applied_decisions`): appended
/// and never rewritten, one file for each day of each team.
pub trait AuditStore {
    /// Appends `line` to the file of the day it was applied, and drops the files of the team's days older than
    /// `keep_days` days before `now`.
    fn append_applied(
        &self,
        org: &Id,
        team: &Id,
        line: &AppliedDecision,
        keep_days: u32,
        now: &str,
    ) -> Result<()>;
    /// The lines kept for a team, oldest first, from the days within `keep_days` days of `now`: a day older than
    /// that is not served, whether or not it has been deleted yet. A line that cannot be read is left out.
    fn applied_lines(&self, org: &Id, team: &Id, keep_days: u32, now: &str)
        -> Vec<AppliedDecision>;
    /// Drops the day files older than `keep_days` days before `now` of every team that has a record on this
    /// disk, those of a team the node no longer runs included. Every file is tried; the first one that could not
    /// be deleted is the error.
    fn prune_applied(&self, keep_days: u32, now: &str) -> Result<()>;
}

/// The decisions this node's account made, oldest first in storage.
pub trait DecisionLogStore {
    /// Adds the record. A log that is there and cannot be read is an error and is left as it is: it is never written
    /// over with a log of the one record.
    fn append_decision(&self, record: &DecisionRecord) -> Result<()>;
    /// At most `limit` records, newest first. A log that is there and cannot be read is an error, not an empty one.
    fn recent_decisions(&self, limit: usize) -> Result<Vec<DecisionRecord>>;
    /// Replaces the record with the same id, if the log still has it. A log that cannot be read is an error and is left
    /// as it is.
    fn replace_decision(&self, record: &DecisionRecord) -> Result<()>;
}

/// Tells the task that delivers the outbox that a parcel is waiting, so that it does not wait for its
/// next round.
pub trait OutboxBell: Send + Sync {
    fn ring(&self);
}

/// Devices waiting to be added, newest last.
pub trait DeviceRequestStore {
    /// The devices waiting to be added: none when the file is not there, and an error naming it when it is there and
    /// cannot be read, so that a request kept is never taken for none and written over.
    fn device_requests(&self) -> Result<Vec<DeviceRequestRecord>>;
    fn save_device_requests(&self, requests: &[DeviceRequestRecord]) -> Result<()>;
    /// Held, for this process and every other one on this data directory, until the guard is dropped: a writer of the
    /// requests takes it before it reads them and keeps it until it has written them back, so that two requests made
    /// at once (a command of the CLI, the node that serves) are both kept. With `wait` it blocks until the holder lets
    /// go (a command of the CLI); without, it tries for a couple of seconds and answers `None` while another still
    /// holds it (the node that serves, which never stalls on a holder that is alive).
    fn lock_device_requests(&self, wait: bool) -> Result<Option<Box<dyn Send>>>;
    /// The first-device approvals this node took (`devices::first_device`), by the digest of each one's signed body,
    /// with when it was taken; written under the same lock. No file is none taken; one that cannot be read or parsed is
    /// an error, so that no approval passes for one not taken.
    fn taken_approvals(&self) -> Result<std::collections::BTreeMap<String, String>>;
    fn save_taken_approvals(
        &self,
        taken: &std::collections::BTreeMap<String, String>,
    ) -> Result<()>;
}

/// The agent keys this node's owner granted (`agent_keys`). A file that is not there is no grants; one that is there
/// and cannot be read or parsed is an error, so that nothing writes over it and no key passes for granted.
pub trait AgentKeyStore {
    fn agent_keys(&self) -> Result<Vec<crate::agent_keys::AgentKeyGrant>>;
    fn save_agent_keys(&self, grants: &[crate::agent_keys::AgentKeyGrant]) -> Result<()>;
    /// Held across processes until the guard is dropped, as `DeviceRequestStore::lock_device_requests` is: a writer
    /// of the grants (a command of the CLI, the node that serves) takes it before it reads them and keeps it until it
    /// has written them back.
    fn lock_agent_keys(&self, wait: bool) -> Result<Option<Box<dyn Send>>>;
    /// The requests agents filed with a key (`agent_keys::AgentAsk`), written under the same lock.
    fn agent_asks(&self) -> Result<Vec<crate::agent_keys::AgentAsk>>;
    fn save_agent_asks(&self, asks: &[crate::agent_keys::AgentAsk]) -> Result<()>;
}

/// The owner's registered APNs device tokens, and the requests already notified. Each read gives what is kept, none
/// (or an empty list) when nothing is, and an error naming the file when what is kept cannot be read.
pub trait PushStore {
    fn push_tokens(&self) -> Result<Vec<PushToken>>;
    fn save_push_tokens(&self, tokens: &[PushToken]) -> Result<()>;
    /// Keys (`org/team/request`) of requests already notified, oldest first. `None` until the first pass.
    fn notified(&self) -> Result<Option<Vec<String>>>;
    fn save_notified(&self, keys: &[String]) -> Result<()>;
    /// What the iPhones were last woken for: the requests that waited for the owner then, and when. `None`
    /// until the first pass has recorded it.
    fn desk_refresh(&self) -> Result<Option<crate::push::DeskRefresh>>;
    fn save_desk_refresh(&self, state: &crate::push::DeskRefresh) -> Result<()>;
    /// The destinations that failed to take a notice and are to be sent it again (docs/protocol.md, "Push notifications"),
    /// oldest first.
    fn push_retries(&self) -> Result<Vec<crate::push_retries::Retry>>;
    fn save_push_retries(&self, retries: &[crate::push_retries::Retry]) -> Result<()>;
    /// The owner's registered Web Push subscriptions, oldest first.
    fn web_subscriptions(&self) -> Result<Vec<WebSubscription>>;
    fn save_web_subscriptions(&self, subscriptions: &[WebSubscription]) -> Result<()>;
}

/// The numbers of the outcome analysis: business data, kept only on this node, appended and never
/// rewritten (see "Outcomes" in docs/protocol.md).
pub trait OutcomeStore {
    /// Every observation of the org, oldest first (in the order they were appended); none when the node has kept none,
    /// and an error when the file cannot be read, so that a number counted or checked against is never one of a shorter
    /// list.
    fn observations(&self, org: &Id) -> Result<Vec<Observation>>;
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
    /// An error when the ledger cannot be read: an epic is never written down again as seen for the first time.
    fn ships(&self, org: &Id) -> Result<Vec<ShipRecord>>;
    /// Appends one record.
    fn append_ship(&self, org: &Id, record: &ShipRecord) -> Result<()>;
}

/// What this node has read of the other nodes of an org, by the node's origin (`peer_about`): none when nothing is
/// kept, and an error naming the file when what is kept cannot be read.
pub trait AboutStore {
    fn peer_abouts(&self, org: &Id) -> Result<BTreeMap<String, PeerAbout>>;
    fn save_peer_abouts(&self, org: &Id, abouts: &BTreeMap<String, PeerAbout>) -> Result<()>;
}

/// What this node keeps of Agency's releases (`releases`): empty when nothing is kept, and an error naming the file when
/// what is kept cannot be read.
pub trait ReleaseStore {
    fn release_book(&self) -> Result<ReleaseBook>;
    fn save_release_book(&self, book: &ReleaseBook) -> Result<()>;
    /// When GitHub published each release, by release.
    fn release_dates(&self) -> Result<BTreeMap<String, String>>;
    fn save_release_dates(&self, dates: &BTreeMap<String, String>) -> Result<()>;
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
    /// The guest record of `email`: none when there is not one, an error when the file is there and cannot be read.
    fn guest(&self, email: &str) -> Result<Option<crate::guests::Guest>>;
    fn put_guest(&self, guest: &crate::guests::Guest) -> Result<()>;
    fn remove_guest(&self, email: &str) -> Result<()>;
    /// Every guest record this node keeps, or an error when the folder or a file in it cannot be read.
    fn guests(&self) -> Result<Vec<crate::guests::Guest>>;
    /// The keys of the requests a guest was told of, like `notified` for the owner; `None` before its first pass, and an
    /// error when its file is there and cannot be read.
    fn guest_notified(&self, guest: &agency_proto::client::GuestRef)
        -> Result<Option<Vec<String>>>;
    fn save_guest_notified(
        &self,
        guest: &agency_proto::client::GuestRef,
        keys: &[String],
    ) -> Result<()>;
    /// Drops the list of requests a guest was told of. Nothing to drop is not an error.
    fn remove_guest_notified(&self, guest: &agency_proto::client::GuestRef) -> Result<()>;
}

/// The app releases the node has seen (`clients_seen`), kept in its data directory: none when nothing is kept, and an
/// error naming the file when what is kept cannot be read.
pub trait ClientsSeenStore {
    fn clients_seen(&self) -> Result<ClientsSeen>;
    fn save_clients_seen(&self, seen: &ClientsSeen) -> Result<()>;
}

/// What kind of client asked for a device (`device_clients`): none when nothing is kept, and an error naming the file when
/// what is kept cannot be read, so that it is never written over. Written under `lock_device_requests`.
pub trait DeviceClientStore {
    fn device_clients(&self) -> Result<DeviceClients>;
    fn save_device_clients(&self, clients: &DeviceClients) -> Result<()>;
}

pub trait ReplicaStore {
    /// What this node last read of a team on another node: none when it has read none, and an error when the file is
    /// there and cannot be read, so that a replica that cannot be read is never taken for one that was never made.
    fn load_replica(&self, org: &Id, team: &Id) -> Result<Option<Replica>>;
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

/// The owner's switches of the available plugins and their attachments (`plugins`), kept in the data directory.
pub trait PluginStore {
    /// None switched on and none attached when nothing was ever kept; an error when something is kept that cannot be
    /// read, which must never be written over.
    fn plugin_state(&self) -> Result<crate::plugins::PluginState>;
    fn save_plugin_state(&self, state: &crate::plugins::PluginState) -> Result<()>;
    /// The last good answer of an attachment, none when none is kept, and an error when one is kept that cannot be
    /// read.
    fn plugin_answer(
        &self,
        attachment: &crate::plugins::AttachmentOf,
    ) -> Result<Option<crate::plugins::KeptAnswer>>;
    /// Keeps it in place of the one before, which a reader sees whole until the new one is.
    fn save_plugin_answer(
        &self,
        attachment: &crate::plugins::AttachmentOf,
        kept: &crate::plugins::KeptAnswer,
    ) -> Result<()>;
    /// Takes it away; none kept is no error.
    fn remove_plugin_answer(&self, attachment: &crate::plugins::AttachmentOf) -> Result<()>;
    /// The record of broken rules: empty when none was ever kept, and an error when one is kept that cannot be read or
    /// holds a time the node cannot compare. It fails closed: an error is never read as an empty record, which would
    /// act again on every open breaking.
    fn rule_breakings(&self) -> Result<crate::plugins::breakings::RuleBreakings>;
    fn save_rule_breakings(&self, record: &crate::plugins::breakings::RuleBreakings) -> Result<()>;
    /// Which plugin output each linked KPI takes its numbers from: none when none was ever kept, and an error when
    /// one is kept that cannot be read, which must never be written over.
    fn kpi_sources(&self) -> Result<crate::plugins::KpiSources>;
    fn save_kpi_sources(&self, sources: &crate::plugins::KpiSources) -> Result<()>;
    /// Since when each linked KPI's numbers are its attachment's: empty when none was ever kept, and an error when one
    /// is kept that cannot be read, which must never be written over or read as empty.
    fn kpi_link_starts(&self) -> Result<crate::plugins::LinkStarts>;
    fn save_kpi_link_starts(&self, starts: &crate::plugins::LinkStarts) -> Result<()>;
}

/// The timelines of the agents of the teams this node runs (`timeline`), one record for each agent.
pub trait TimelineStore {
    /// None when nothing is kept of the agent, and an error when something is kept that cannot be read, which is
    /// never written over.
    fn timeline(&self, org: &Id, team: &Id, agent: &str) -> Result<Option<TimelineRecord>>;
    fn save_timeline(
        &self,
        org: &Id,
        team: &Id,
        agent: &str,
        record: &TimelineRecord,
    ) -> Result<()>;
    /// Takes it away; none kept is no error.
    fn remove_timeline(&self, org: &Id, team: &Id, agent: &str) -> Result<()>;
    /// The agents of a team something is kept of. A file that cannot be read is told of and stops nothing.
    fn timeline_agents(&self, org: &Id, team: &Id) -> Result<TimelineAgents>;
    /// How many agents of a team something is kept of, those of files that cannot be read among them.
    fn timeline_count(&self, org: &Id, team: &Id) -> Result<usize>;
    /// The teams something is kept of. An org's folder that cannot be listed is told of and stops nothing.
    fn timeline_teams(&self) -> Result<TimelineTeams>;
}

/// The teams timelines are kept of.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimelineTeams {
    /// The teams that can be listed, each with its org.
    pub teams: Vec<(Id, Id)>,
    /// Why each of the other orgs' folders cannot be listed.
    pub unreadable: Vec<String>,
}

/// What is kept of the agents of one team.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimelineAgents {
    /// The agents whose files can be read, by name.
    pub names: Vec<String>,
    /// Why each of the other files cannot be read.
    pub unreadable: Vec<String>,
}

/// What people keep of their requests: the ones they have put off (`holds`), and how far they have seen the replies
/// to those they are in talk about (`request_talk`).
pub trait HoldStore: Send + Sync {
    /// Every hold; the default when none is kept, and an error when the file is there and cannot be read or parsed, so
    /// that nothing writes over it.
    fn request_holds(&self) -> Result<crate::holds::RequestHolds>;
    fn save_request_holds(&self, holds: &crate::holds::RequestHolds) -> Result<()>;
    /// Every record of what was seen; the default and an error as `request_holds` has them.
    fn request_seen(&self) -> Result<crate::request_talk::RequestsSeen>;
    fn save_request_seen(&self, seen: &crate::request_talk::RequestsSeen) -> Result<()>;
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
    + DeviceClientStore
    + AgentKeyStore
    + PushStore
    + OutcomeStore
    + ShipLedger
    + AboutStore
    + ReleaseStore
    + BoundReaderStore
    + ClientsSeenStore
    + OwnOriginStore
    + GuestStore
    + AuditStore
    + PluginStore
    + TimelineStore
    + HoldStore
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
            + DeviceClientStore
            + AgentKeyStore
            + PushStore
            + OutcomeStore
            + ShipLedger
            + AboutStore
            + ReleaseStore
            + BoundReaderStore
            + ClientsSeenStore
            + OwnOriginStore
            + GuestStore
            + AuditStore
            + PluginStore
            + TimelineStore
            + HoldStore
            + Send
            + Sync,
    > Store for T
{
}
