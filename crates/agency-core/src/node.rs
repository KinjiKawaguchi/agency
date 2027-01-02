//! A node's shared state: its configuration, its account key, and the ports its use cases use.
use crate::config::{HostedTeam, NodeConfig};
use crate::error::{Error, ErrorKind, Result};
use crate::ports::{
    Clock, DeliverySource, FundingSource, Journal, Notifier, OutboxBell, Peers, Random, RootKeys,
    Store, TeamRuntime, WriteLock,
};
use agency_proto::clock::{self, OffsetDateTime};
use agency_proto::org::SignedOrg;
use agency_proto::{AccountKey, Id};
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, RwLock};

pub struct Ports {
    pub store: Arc<dyn Store>,
    pub peers: Arc<dyn Peers>,
    pub runtime: Arc<dyn TeamRuntime>,
    pub clock: Arc<dyn Clock>,
    pub random: Arc<dyn Random>,
    pub lock: Arc<dyn WriteLock>,
    pub funding: Arc<dyn FundingSource>,
    pub delivery: Arc<dyn DeliverySource>,
    pub notifier: Arc<dyn Notifier>,
    pub journal: Arc<dyn Journal>,
    pub root_keys: Arc<dyn RootKeys>,
    pub sequencer_keys: Arc<dyn crate::ports::SequencerKeys>,
}

pub struct Node {
    ports: Ports,
    key: AccountKey,
    config: RwLock<NodeConfig>,
    /// The signed reads accepted recently, with when they were signed (see `accept_read_once`).
    reads: Mutex<HashMap<String, OffsetDateTime>>,
    /// Rung when a parcel is queued for the background (see `set_outbox_bell`).
    bell: OnceLock<Arc<dyn OutboxBell>>,
    /// The commit this node's binary was built from, when the build knew it (see `set_build`).
    build: OnceLock<agency_proto::about::Build>,
    /// The plugins built into this node's release (see `set_built_ins`).
    built_ins: OnceLock<crate::plugins::built_in::BuiltIns>,
    /// Held while a decision is checked against what the node already kept and queued, so that two sends
    /// of one envelope keep one parcel. Never held across an await.
    intake: Mutex<()>,
    /// The order of the writes of the holds and of the answers that end them (`holds`). Never held across an await.
    holds: Mutex<crate::holds::HoldOrder>,
    /// Serializes the writes of the accounts that read bound (`change_bound_readers`).
    bound_readers_lock: Mutex<()>,
    /// Whether the owner has been told that the file of those accounts cannot be read.
    is_unreadable_said: AtomicBool,
    /// Whether the owner has been told that the file of the origins this node has had cannot be read.
    is_own_origins_unreadable_said: AtomicBool,
    /// The moves away of teams the log has said (org, team and the origin it moved to), once each (`team_moves`).
    moved_away_said: Mutex<std::collections::HashSet<(Id, Id, String)>>,
    /// When each other node (by its origin as the node writes it) last answered this node, other than to a read of a
    /// team's view: a replica waiting for such a node is read at the next pass (`views`). Kept in memory only, and
    /// never written to a replica, so it cannot overwrite what a read saved.
    answers: Mutex<HashMap<String, OffsetDateTime>>,
    heard: Arc<crate::waits_on::Heard>,
    /// When each delegation's key asked the mark path, in the last hour (agency#684): counted in memory only, since a
    /// restart losing them costs the key no more than another hour's requests.
    unit_requests: Mutex<HashMap<(Id, Id), Vec<OffsetDateTime>>>,
    /// When the owner's devices asked to sign a held change of each org on an approval, in the last minute
    /// (`held_approvals`): counted in memory only, since a restart losing them costs at most another minute's approvals.
    approvals_asked: Mutex<HashMap<Id, Vec<OffsetDateTime>>>,
    /// When each agent's batches of timeline changes were taken, in the last minute (`timeline::intake`): counted in
    /// memory only, since a restart losing them costs at most another minute's batches.
    timeline_batches: Mutex<HashMap<(Id, Id, String), Vec<OffsetDateTime>>>,
    /// Who the agents of each hosted team were in the view of it read last (see `timeline::last_view`), in memory only.
    last_views: crate::timeline::last_view::LastViews,
    /// The root key's presence prompts on this node's screen (see `screen_prompts`); in memory only.
    screen_prompts: Arc<Mutex<crate::screen_prompts::Prompts>>,
    /// The approved drafts the owner was asked about on this node's screen (see `draft_presence`); in memory only.
    drafts_asked: Arc<Mutex<crate::draft_presence::DraftsAsked>>,
    /// When a catch-up of an org to a version, started by a posted version, last failed (see `orgs::receive_posted`):
    /// in memory only, so that the reposts of one version read the root's node once a `CATCH_UP_WAIT_SECONDS`.
    failed_catch_ups: Mutex<HashMap<(Id, u64), OffsetDateTime>>,
    /// Whether this node answers requests (`agency serve`): it then never waits on the lock of an org's versions,
    /// which a command of the CLI may hold across a presence prompt (see `orgs::hold_versions`).
    is_serving: AtomicBool,
    /// The owner's view of the nodes' funding, given again for a minute (`funding_overview`). The route is the owner's
    /// alone, so it is kept for one viewer; in memory only.
    funding_overview: Mutex<Option<crate::funding_overview::KeptOverview>>,
    /// The owner's view of which version each node of an org holds, given again for a few seconds
    /// (`convergence::org_convergence`), by org; in memory only.
    convergence: Mutex<HashMap<Id, crate::convergence::KeptConvergence>>,
    /// What GitHub said for the org's progress, given again for a minute (`progress_github`): one slot, since the
    /// route is the owner's alone; in memory only.
    progress_github: Mutex<Option<crate::progress_github::KeptGithub>>,
    /// What was said in the log of explanations left out of the views of teams on other nodes (see `views::refresh`).
    left_out_said: crate::views::LeftOutSaid,
    /// The held answers to messages that the node has not read back yet (see `agent_tools::talk_reply`).
    held_answers: crate::agent_tools::HeldAnswers,
    /// The calls agent keys made: the signatures taken and each key's last minute (see `agent_keys::admit`).
    agent_calls: crate::agent_keys::AgentCalls,
    /// The outbox's lanes a delivery has in hand (see `outbox::deliver_due`); in memory only.
    outbox_lanes: crate::outbox::LanesInFlight,
    in_hand: crate::in_hand::InHand,
    /// The last describe of each available plugin (see `plugins::describe_all`), in memory only.
    plugin_descriptions: crate::plugins::Descriptions,
    /// How the last read of each plugin attachment since the start ended (see `plugins::read_due`), in memory only.
    plugin_readings: crate::plugins::Readings,
    /// What each team's harness answered for the settings the node last handed it (see `harness_settings`), in memory
    /// only: they are handed again at every start.
    harness_settings: crate::harness_settings::Answers,
    /// The teams the last pass of `apply_served_teams` worked out, in memory only.
    served_applied: crate::served_teams::Applied,
    /// For each org, the current version the node last worked out and the latest version before it that no agent's
    /// key signed (`decided_of`), in memory only.
    decided: Mutex<HashMap<Id, DecidedOf>>,
}

/// The current version of an org the node last worked out, and the latest version up to it that no agent's key signed.
type DecidedOf = (u64, Option<Arc<SignedOrg>>);

/// An origin as the node writes it (`home_node_origin`), or as it was given when it is no such origin.
fn answer_key(origin: &str) -> String {
    agency_proto::client::home_node_origin(origin).unwrap_or_else(|| origin.to_owned())
}

/// What the journal says of a file of the accounts that read bound which cannot be read.
fn unreadable_line(error: &crate::error::Error) -> String {
    format!(
        "bound-readers.json cannot be read ({error}); it is left as it is, and reads that name no node are taken as before until it is mended or removed"
    )
}

/// What the journal and `agency status` say of the file of the origins this node has had when it cannot be read.
pub fn own_origins_unreadable_line(error: &crate::error::Error) -> String {
    format!(
        "own-origins.json cannot be read ({error}); it is left as it is, and only the origin this node is configured with now is read as its own until it is mended or removed"
    )
}

/// At most this many recent signed reads are remembered. A signature is remembered only once it is
/// valid, so only members fill it; beyond it, the oldest are forgotten first.
const READS_KEPT: usize = 10_000;

/// How long the reposts of one version wait after its catch-up failed before another read of the root's node.
pub const CATCH_UP_WAIT_SECONDS: i64 = 60;

impl Node {
    /// `key` is this node's account key; it never leaves the node.
    pub fn open(ports: Ports, key: AccountKey) -> Result<Self> {
        let config = ports.store.load_config()?;
        let started_at = ports.clock.now();
        let heard = Arc::<crate::waits_on::Heard>::default();
        let peers =
            crate::waits_on::HeardPeers::new(ports.peers, heard.clone(), ports.clock.clone());
        let ports = Ports {
            peers: Arc::new(peers),
            ..ports
        };
        let node = Self {
            ports,
            key,
            config: RwLock::new(config),
            reads: Mutex::default(),
            bell: OnceLock::new(),
            build: OnceLock::new(),
            built_ins: OnceLock::new(),
            intake: Mutex::new(()),
            holds: Mutex::default(),
            bound_readers_lock: Mutex::default(),
            is_unreadable_said: AtomicBool::new(false),
            is_own_origins_unreadable_said: AtomicBool::new(false),
            moved_away_said: Mutex::default(),
            answers: Mutex::default(),
            heard,
            unit_requests: Mutex::default(),
            approvals_asked: Mutex::default(),
            timeline_batches: Mutex::default(),
            last_views: Default::default(),
            screen_prompts: Default::default(),
            drafts_asked: Default::default(),
            failed_catch_ups: Mutex::default(),
            is_serving: AtomicBool::new(false),
            funding_overview: Mutex::default(),
            convergence: Mutex::default(),
            progress_github: Mutex::default(),
            left_out_said: crate::views::LeftOutSaid::default(),
            held_answers: crate::agent_tools::HeldAnswers::default(),
            agent_calls: crate::agent_keys::AgentCalls::new(started_at),
            outbox_lanes: crate::outbox::LanesInFlight::default(),
            in_hand: crate::in_hand::InHand::default(),
            plugin_descriptions: crate::plugins::Descriptions::default(),
            plugin_readings: crate::plugins::Readings::default(),
            harness_settings: crate::harness_settings::Answers::default(),
            served_applied: crate::served_teams::Applied::default(),
            decided: Mutex::default(),
        };
        node.remember_own_origin()?;
        crate::conversations::begin_reads(&node)?;
        Ok(node)
    }

    /// Adds the origin this node is configured with now to those it has been configured with, which are all kept:
    /// a team placed here under any of them, however long ago, is still known to have been here (see
    /// `team_moves::moved_to`). Each origin is kept once, so the list grows only with a new one. A `url` that is no
    /// origin a client could use is not kept.
    fn remember_own_origin(&self) -> Result<()> {
        let Some(origin) = agency_proto::client::home_node_origin(&self.url()) else {
            return Ok(());
        };
        let Ok(mut kept) = self.store().own_origins() else {
            // Left as it is, never written over; `own_origins` says so.
            return Ok(());
        };
        if kept.contains(&origin) {
            return Ok(());
        }
        kept.push(origin);
        self.store().save_own_origins(&kept)
    }

    /// The origins this node has been configured with, as `home_node_origin` writes them: the ones kept at each
    /// start, and the one it is configured with now. A team's place that names any of them is this node, so a
    /// version that only renames the node's own origin moves no team.
    pub fn own_origins(&self) -> Vec<String> {
        let mut origins = self.store().own_origins().unwrap_or_else(|error| {
            if !self
                .is_own_origins_unreadable_said
                .swap(true, Ordering::Relaxed)
            {
                self.journal()
                    .warn("federation", &own_origins_unreadable_line(&error));
            }
            vec![]
        });
        if let Some(now) = agency_proto::client::home_node_origin(&self.url()) {
            if !origins.contains(&now) {
                origins.push(now);
            }
        }
        origins
    }

    /// Whether this is the first time the move of `team` to `origin` is said; remembered in memory only, so a restart
    /// says it once more.
    pub(crate) fn is_first_said_moved(&self, org: &Id, team: &Id, origin: &str) -> bool {
        self.moved_away_said
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert((org.clone(), team.clone(), origin.to_owned()))
    }

    /// Sets what is rung when a parcel is queued. Set once, by the process that delivers the outbox.
    pub fn set_outbox_bell(&self, bell: Arc<dyn OutboxBell>) {
        let _ = self.bell.set(bell);
    }

    /// Tells the node which commit its binary was built from, for the Client API's about answer. Set once, at start.
    pub fn set_build(&self, build: agency_proto::about::Build) {
        let _ = self.build.set(build);
    }

    /// Tells the node which plugins are built into it, for the plugin list and the words of their entries. Set once, at
    /// start.
    pub fn set_built_ins(&self, built_ins: crate::plugins::built_in::BuiltIns) {
        let _ = self.built_ins.set(built_ins);
    }

    /// The plugins built into this node: none until `set_built_ins`.
    pub fn built_ins(&self) -> crate::plugins::built_in::BuiltIns {
        self.built_ins.get().cloned().unwrap_or_default()
    }

    /// The commit this node was built from, when it is known.
    pub fn build(&self) -> Option<&agency_proto::about::Build> {
        self.build.get()
    }

    pub(crate) fn ring_outbox_bell(&self) {
        if let Some(bell) = self.bell.get() {
            bell.ring();
        }
    }

    pub(crate) fn hold_order(&self) -> MutexGuard<'_, crate::holds::HoldOrder> {
        self.holds
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn intake(&self) -> MutexGuard<'_, ()> {
        self.intake
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Accepts a valid signed read once. A signed read is good for `SKEW_SECONDS` either way of its
    /// time, so a copy of it could be sent again; the same signature within that window is refused.
    /// Entries are dropped once their time is out of the window.
    pub fn accept_read_once(&self, signature: &str, signed_at: OffsetDateTime) -> bool {
        let window = clock::Duration::seconds(crate::read_auth::SKEW_SECONDS);
        let now = self.now();
        let mut reads = self
            .reads
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        reads.retain(|_, at| (now - *at).abs() <= window);
        if reads.contains_key(signature) {
            return false;
        }
        if reads.len() >= READS_KEPT {
            let oldest = reads
                .iter()
                .min_by_key(|(_, at)| **at)
                .map(|(key, _)| key.clone());
            if let Some(oldest) = oldest {
                reads.remove(&oldest);
            }
        }
        reads.insert(signature.to_owned(), signed_at);
        true
    }

    /// Whether a catch-up of `org` to `target` failed less than `CATCH_UP_WAIT_SECONDS` ago.
    pub(crate) fn is_catch_up_waiting(&self, org: &Id, target: u64) -> bool {
        let wait = clock::Duration::seconds(CATCH_UP_WAIT_SECONDS);
        let now = self.now();
        let failed = self
            .failed_catch_ups
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        failed
            .get(&(org.clone(), target))
            .is_some_and(|at| now - *at < wait)
    }

    /// Notes how a catch-up of `org` to `target` ended, and forgets the failures older than the wait.
    pub(crate) fn note_catch_up(&self, org: &Id, target: u64, is_failed: bool) {
        let wait = clock::Duration::seconds(CATCH_UP_WAIT_SECONDS);
        let now = self.now();
        let mut failed = self
            .failed_catch_ups
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        failed.retain(|_, at| now - *at < wait);
        if is_failed {
            failed.insert((org.clone(), target), now);
        } else {
            failed.remove(&(org.clone(), target));
        }
    }

    /// The accounts whose node signs reads that name this node (see `read_auth`). When the file that keeps them
    /// cannot be read they are taken as none, so that reads keep being answered, and the owner is told once.
    pub(crate) fn bound_readers(&self) -> Result<BTreeSet<Id>> {
        self.store().bound_readers().inspect_err(|error| {
            if !self.is_unreadable_said.swap(true, Ordering::Relaxed) {
                self.journal().warn("federation", &unreadable_line(error));
            }
        })
    }

    /// Changes the accounts whose node signs reads that name this node, one change at a time, and keeps the
    /// result in the data directory when it differs. A file that cannot be read is left as it is, never written
    /// over, and said in the journal; a failure to keep the result is said too, and the accounts are then taken
    /// as before.
    pub(crate) fn change_bound_readers(&self, change: impl FnOnce(&mut BTreeSet<Id>)) {
        let _one_at_a_time = self
            .bound_readers_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let before = match self.store().bound_readers() {
            Ok(before) => before,
            Err(error) => {
                self.journal().warn("federation", &unreadable_line(&error));
                return;
            }
        };
        let mut after = before.clone();
        change(&mut after);
        if after == before {
            return;
        }
        if let Err(error) = self.store().save_bound_readers(&after) {
            self.journal().warn(
                "federation",
                &format!(
                    "could not keep which accounts read in the form that names this node: {error}"
                ),
            );
        }
    }

    pub(crate) fn heard(&self) -> &crate::waits_on::Heard {
        &self.heard
    }

    /// Notes that the node at `origin` has just answered this node.
    pub(crate) fn note_answer(&self, origin: &str) {
        let key = answer_key(origin);
        let mut answers = self
            .answers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        answers.insert(key, self.now());
    }

    /// When the node at `origin` last answered this node, other than to a read of a team's view.
    pub(crate) fn answered_at(&self, origin: &str) -> Option<OffsetDateTime> {
        let answers = self
            .answers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        answers.get(&answer_key(origin)).copied()
    }

    pub fn store(&self) -> &dyn Store {
        self.ports.store.as_ref()
    }

    pub(crate) fn peers(&self) -> &dyn Peers {
        self.ports.peers.as_ref()
    }

    pub(crate) fn runtime(&self) -> &dyn TeamRuntime {
        self.ports.runtime.as_ref()
    }

    pub(crate) fn random(&self) -> [u8; 16] {
        self.ports.random.bytes16()
    }

    pub(crate) fn funding(&self) -> &dyn FundingSource {
        self.ports.funding.as_ref()
    }

    pub(crate) fn delivery(&self) -> &dyn DeliverySource {
        self.ports.delivery.as_ref()
    }

    pub(crate) fn left_out_said(&self) -> &crate::views::LeftOutSaid {
        &self.left_out_said
    }

    pub(crate) fn plugin_descriptions(&self) -> &crate::plugins::Descriptions {
        &self.plugin_descriptions
    }

    pub(crate) fn plugin_readings(&self) -> &crate::plugins::Readings {
        &self.plugin_readings
    }

    /// What each team's harness answered for the settings the node last handed it.
    pub fn harness_settings(&self) -> &crate::harness_settings::Answers {
        &self.harness_settings
    }

    pub(crate) fn last_views(&self) -> &crate::timeline::last_view::LastViews {
        &self.last_views
    }

    pub(crate) fn held_answers(&self) -> &crate::agent_tools::HeldAnswers {
        &self.held_answers
    }

    pub(crate) fn agent_calls(&self) -> &crate::agent_keys::AgentCalls {
        &self.agent_calls
    }

    pub(crate) fn outbox_lanes(&self) -> &crate::outbox::LanesInFlight {
        &self.outbox_lanes
    }

    pub(crate) fn in_hand(&self) -> &crate::in_hand::InHand {
        &self.in_hand
    }

    pub(crate) fn journal(&self) -> &dyn Journal {
        self.ports.journal.as_ref()
    }

    pub(crate) fn notifier(&self) -> &dyn Notifier {
        self.ports.notifier.as_ref()
    }

    /// Whether signing with the org's current root key asks for something that only a person can give (a keychain's
    /// presence, a passphrase typed at the terminal). False for an org this node holds no root key of.
    pub fn root_key_asks(&self, org: &Id) -> Result<bool> {
        Ok(self
            .store()
            .load_org(org)?
            .is_some_and(|doc| self.root_keys().asks_for(org, &doc.body.root.public_key)))
    }

    pub(crate) fn root_keys(&self) -> &dyn RootKeys {
        self.ports.root_keys.as_ref()
    }

    /// Marks this node as the one that answers requests: from now on a writer of a version is refused at once
    /// (503) while a command holds the org's versions, instead of waiting for it.
    pub fn serves(&self) {
        self.is_serving
            .store(true, std::sync::atomic::Ordering::Relaxed);
        crate::decisions::find_cut_short(self);
    }

    pub(crate) fn is_serving(&self) -> bool {
        self.is_serving.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub(crate) fn sequencer_keys(&self) -> &dyn crate::ports::SequencerKeys {
        self.ports.sequencer_keys.as_ref()
    }

    pub(crate) fn screen_prompts(&self) -> &Arc<Mutex<crate::screen_prompts::Prompts>> {
        &self.screen_prompts
    }

    pub(crate) fn drafts_asked(&self) -> &Arc<Mutex<crate::draft_presence::DraftsAsked>> {
        &self.drafts_asked
    }

    pub(crate) fn write_lock(&self) -> &dyn WriteLock {
        self.ports.lock.as_ref()
    }

    pub fn key(&self) -> &AccountKey {
        &self.key
    }

    pub fn now(&self) -> OffsetDateTime {
        self.ports.clock.now()
    }

    /// Done once `wait` has passed on the wall clock (`Clock::sleep`).
    pub(crate) fn sleep(
        &self,
        wait: std::time::Duration,
    ) -> futures_util::future::BoxFuture<'static, ()> {
        self.ports.clock.sleep(wait)
    }

    /// The node's time zone, as the offset from UTC now.
    pub fn utc_offset(&self) -> clock::UtcOffset {
        self.ports.clock.utc_offset()
    }

    /// The current time as RFC 3339 UTC text.
    pub fn now_text(&self) -> String {
        clock::format(self.now())
    }

    pub fn config(&self) -> NodeConfig {
        self.config
            .read()
            .map(|one| one.clone())
            .unwrap_or_else(|poisoned| poisoned.into_inner().clone())
    }

    /// Edits the configuration and saves it. The edit is made to the file as it is now, under the lock of the
    /// configuration, and not to this node's copy in memory: a change that another process made to the file (a command
    /// of the CLI, while this node serves) is kept, and this node takes it up with its own.
    /// Counts a request of the mark path by the key of `unit` of `org`: false when it asked `limit` times in the last
    /// hour already.
    pub(crate) fn take_unit_request(&self, org: &Id, unit: &Id, limit: usize) -> bool {
        let now = self.now();
        let mut all = self
            .unit_requests
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let asked = all.entry((org.clone(), unit.clone())).or_default();
        asked.retain(|at| Self::counts_as_request(now, *at));
        if asked.len() >= limit {
            return false;
        }
        asked.push(now);
        true
    }

    fn counts_as_request(now: OffsetDateTime, at: OffsetDateTime) -> bool {
        (now - at).whole_seconds() < 60 * 60
    }

    /// Inspect the same rolling hour without inserting a bucket or pruning it.
    pub(crate) fn unit_request_available(
        &self,
        org: &Id,
        unit: &Id,
        limit: usize,
        now: OffsetDateTime,
    ) -> bool {
        self.unit_requests
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&(org.clone(), unit.clone()))
            .map_or(0, |asked| {
                asked
                    .iter()
                    .filter(|at| Self::counts_as_request(now, **at))
                    .count()
            })
            < limit
    }

    /// Counts an approval the owner's devices sent for a held change of `org`, taken or not: false when `limit` came in
    /// the last minute already.
    pub(crate) fn take_approval(&self, org: &Id, limit: usize) -> bool {
        let now = self.now();
        let mut all = self
            .approvals_asked
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let asked = all.entry(org.clone()).or_default();
        asked.retain(|at| (now - *at).whole_seconds() < 60);
        if asked.len() >= limit {
            return false;
        }
        asked.push(now);
        true
    }

    /// Counts a batch of an agent's timeline changes: false when `limit` came in the last minute already.
    pub(crate) fn take_timeline_batch(
        &self,
        org: &Id,
        team: &Id,
        agent: &str,
        limit: usize,
    ) -> bool {
        let now = self.now();
        let mut all = self
            .timeline_batches
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        all.retain(|_, taken| {
            taken.retain(|at| (now - *at).whole_seconds() < 60);
            !taken.is_empty()
        });
        let taken = all
            .entry((org.clone(), team.clone(), agent.to_owned()))
            .or_default();
        if taken.len() >= limit {
            return false;
        }
        taken.push(now);
        true
    }

    pub fn update_config(&self, edit: impl FnOnce(&mut NodeConfig)) -> Result<()> {
        // A command of the CLI waits for another one; the node that serves never stalls on a holder that is alive.
        let Some(_file) = self.ports.store.lock_config(!self.is_serving())? else {
            return Err(Error::new(
                ErrorKind::Unavailable,
                "the configuration is being changed by a command on this node; try again in a moment",
            ));
        };
        let mut fresh = self.ports.store.load_config()?;
        edit(&mut fresh);
        self.ports.store.save_config(&fresh)?;
        *self
            .config
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = fresh;
        self.remember_own_origin()
    }

    /// The team, if this node serves it (`served_teams`): the definition places it here and names its owner, or this
    /// node's own entry runs it while the definition does not describe it. A team the org removed, or moved away from a
    /// node that described it, is not served; nor is a team whose org's definition the node keeps and cannot read:
    /// whether the org still lists it is not known. Worked out again at every call, so a new version is served from the
    /// moment it is kept.
    pub fn hosted(&self, org: &Id, team: &Id) -> Option<HostedTeam> {
        self.served_in(std::slice::from_ref(org))
            .teams
            .into_iter()
            .find(|one| &one.org == org && &one.team == team)
    }

    /// Every team this node serves, and the teams the definition places here that it does not serve, with why
    /// (`served_teams::work_out`).
    pub fn served_teams(&self) -> crate::served_teams::Served {
        self.served_in(&crate::served_teams::orgs_of(&self.config()))
    }

    fn served_in(&self, orgs: &[Id]) -> crate::served_teams::Served {
        let config = self.config();
        let origin = agency_proto::client::home_node_origin(&config.url);
        let named = crate::served_teams::named_runtime(&config, self.store());
        let local = crate::served_teams::Local::of(&config, origin.as_deref(), &named);
        crate::served_teams::from_store(self.store(), orgs, &local, &|doc| self.decided_of(doc))
    }

    /// The latest kept version of `current`'s org that no agent's key signed (`served_teams::decided_version`), kept
    /// in memory for each current version, since every read of a team asks it. An answer that the history is not kept
    /// is not remembered, so a version put back in the history decides from the next read.
    fn decided_of(&self, current: &SignedOrg) -> Option<Arc<SignedOrg>> {
        let key = (current.body.org.clone(), current.body.version);
        let mut kept = self
            .decided
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some((version, decided)) = kept.get(&key.0) {
            if *version == key.1 {
                return decided.clone();
            }
        }
        let decided = crate::served_teams::decided_version(self.store(), current).map(Arc::new);
        if decided.is_some() {
            kept.insert(key.0, (key.1, decided.clone()));
        }
        decided
    }

    /// Works out the teams this node serves and keeps them, answering what changed since the last pass, for the log
    /// (`served_teams::Applied`).
    pub fn apply_served_teams(&self) -> Vec<String> {
        let served = self.served_teams();
        self.last_views.keep_only(&served.teams);
        self.served_applied.apply(&served)
    }

    /// Every team of this node's configuration, with the owner and participants its org's definition names for it
    /// (`HostedTeam::as_defined`), whether or not it is served, and then each team served from the definition alone. A
    /// team whose org's definition cannot be read keeps this node's own: what the definition says of it is not known.
    pub fn hosted_teams(&self) -> Vec<HostedTeam> {
        let entries: Vec<HostedTeam> = self
            .config()
            .teams
            .into_iter()
            .map(|hosted| {
                let doc = self.store().load_org_shared(&hosted.org).ok().flatten();
                hosted.as_defined(doc.as_ref().map(|doc| &doc.body))
            })
            .collect();
        let defined_only: Vec<HostedTeam> = self
            .served_teams()
            .teams
            .into_iter()
            .filter(|one| {
                !entries
                    .iter()
                    .any(|entry| entry.org == one.org && entry.team == one.team)
            })
            .collect();
        entries.into_iter().chain(defined_only).collect()
    }

    pub fn runs_here(&self, org: &Id, team: &Id) -> bool {
        self.hosted(org, team).is_some()
    }

    pub fn account(&self) -> Id {
        self.config().account.id
    }

    pub fn url(&self) -> String {
        self.config().url
    }

    pub(crate) fn kept_funding_overview(&self) -> Option<crate::funding_overview::KeptOverview> {
        self.funding_overview
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub(crate) fn kept_convergence(&self, org: &Id) -> Option<crate::convergence::KeptConvergence> {
        self.convergence
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(org)
            .cloned()
    }

    pub(crate) fn keep_convergence(&self, org: &Id, kept: crate::convergence::KeptConvergence) {
        self.convergence
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(org.clone(), kept);
    }

    pub(crate) fn kept_progress_github(&self) -> Option<crate::progress_github::KeptGithub> {
        self.progress_github
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub(crate) fn keep_progress_github(&self, kept: crate::progress_github::KeptGithub) {
        *self
            .progress_github
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(kept);
    }

    pub(crate) fn keep_funding_overview(&self, kept: crate::funding_overview::KeptOverview) {
        *self
            .funding_overview
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(kept);
    }
}
