//! Nodes for the integration tests: each in its own data directory, on its own port, with a manual clock
//! at T0 and an in-memory team runtime.
#![allow(dead_code)]
pub mod access;
pub mod agent_keys;
pub mod agent_unit;
pub mod built_in_fake;
pub mod claims;
pub mod drafts;
pub mod evaluation;
pub mod guests;
pub mod handoff;
pub mod harness_runtime;
pub mod oidc_issuer;
pub mod plugin_reads;
pub mod plugins;
pub mod port;
pub mod recovery;
pub mod talk;
pub mod team_nodes;
pub mod timelines;

use agency_adapters::access::CertSource;
use agency_adapters::client_api::Assets;
use agency_adapters::files::DataDir;
use agency_adapters::launch::Launch;
use agency_adapters::memory::{
    CountingRandom, ManualClock, MemoryDelivery, MemoryNotifier, MemoryRootKeys, MemoryRuntime,
    MemoryRuntimeState,
};
use agency_core::config::{Account, HostedTeam, NodeConfig, RuntimeCommand};
use agency_core::federation_config::FederationConfig;
use agency_core::invites::{self, join};
use agency_core::ports::{ConfigStore, TeamRuntime};
use agency_core::{orgs, Node};
use agency_node::{Opened, Overrides};
use agency_proto::org::TeamPlace;
use agency_proto::{Id, Payload, Role};
use reqwest::{Client, RequestBuilder, Response, StatusCode};
use serde_json::Value;
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tempfile::TempDir;
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

/// The write token every test node embeds in its page.
pub const TOKEN: &str = "test-token-0123456789abcdef";

/// Web client files for tests: an index page, one script, and a stand-in for the relay pages of a mock and of a
/// request's page (they hold the token placeholder, which the node fills in `index.html` only) and their scripts, and
/// the web client's own landing page of a claim link with its style and script.
pub struct TestWeb;

/// What stands for the compressed bytes of `assets/app.js`: the node sends them as they are and never reads them.
pub const APP_COMPRESSED: &[u8] = b"\x1f\x8b the compressed script";

impl Assets for TestWeb {
    fn get(&self, path: &str) -> Option<Cow<'static, [u8]>> {
        let files: HashMap<&str, &[u8]> = HashMap::from([
            (
                "index.html",
                b"<html><head><meta name=\"agency-token\" content=\"__AGENCY_TOKEN__\" /><title>Agency</title></head><body></body></html>" as &[u8],
            ),
            ("assets/app.js", b"console.log(1)"),
            ("assets/app.js.gz", APP_COMPRESSED),
            // A build without the twin of this one.
            ("assets/app.css", b"a { color: red }"),
            // No build writes this. It shows that the page would be sent as it is even then.
            ("index.html.gz", b"never sent"),
            (
                "frame/mock.html",
                b"<!doctype html><meta name=\"agency-token\" content=\"__AGENCY_TOKEN__\"><script src=\"mock.js\"></script>" as &[u8],
            ),
            ("frame/mock.js", b"console.log(2)"),
            (
                "frame/page.html",
                b"<!doctype html><meta name=\"agency-token\" content=\"__AGENCY_TOKEN__\"><script src=\"page.js\"></script>" as &[u8],
            ),
            ("frame/page.js", b"console.log(3)"),
            ("claim.html", include_bytes!("../../../../web/public/claim.html")),
            ("landing/claim.css", include_bytes!("../../../../web/public/landing/claim.css")),
            ("landing/claim.js", include_bytes!("../../../../web/public/landing/claim.js")),
        ]);
        files.get(path).map(|bytes| Cow::Borrowed(*bytes))
    }
}

/// Every node in these tests reads this time; nothing depends on the wall clock.
pub const T0: &str = "2026-11-24T12:00:00Z";

pub fn memory_runtime() -> (Arc<dyn TeamRuntime>, Arc<Mutex<MemoryRuntimeState>>) {
    let runtime = MemoryRuntime::default();
    let state = runtime.0.clone();
    (Arc::new(runtime), state)
}

pub fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

pub struct Running {
    pub node: Arc<Node>,
    pub clock: ManualClock,
    /// Records the notifications the node sends; it sends none until a token is registered.
    pub notifier: MemoryNotifier,
    /// The delivery facts the node reads; none until a test sets them.
    pub delivery: MemoryDelivery,
    /// The org root keys the node holds; a test can make it refuse to sign.
    pub root_keys: Arc<MemoryRootKeys>,
    /// The sequencer keys the node holds; a test reads how many marks it made.
    pub sequencer_keys: Arc<agency_adapters::memory::MemorySequencerKeys>,
    opened: Opened,
    pub port: u16,
    /// The port, held from the moment it was chosen until the node is dropped (stopped or not), so that no test binds a
    /// number it does not hold: another test that binds port 0 is handed the ports that were let go.
    held: port::HeldPort,
    /// The socket the node serves on, kept while the node is paused for a restart; none while it is stopped.
    listening: Option<std::net::TcpListener>,
    server: Option<JoinHandle<()>>,
    _dir: TempDir,
}

impl Running {
    /// Where the node listens.
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// The URL other nodes know this node by, and where it listens.
    pub fn reached_at(&self) -> (String, String) {
        (self.node.config().url.clone(), self.url())
    }

    /// The node's log, for work a test starts as the running node would.
    pub fn logger(&self) -> agency_adapters::logging::Logger {
        self.opened.logger().clone()
    }

    /// What `agency serve` does at its start about the weak keys in the data directory.
    pub fn warn_of_weak_keys(&self) {
        self.opened.warn_of_weak_keys();
    }

    /// The node's data directory.
    pub fn data_dir(&self) -> std::path::PathBuf {
        self._dir.path().join("node")
    }

    /// Writes `doc` over the version of its number that the node keeps: a test's way to give a node a copy of
    /// the org that differs from what it took. A store keeps one version of each number and refuses another
    /// (agency#794), so the kept one is taken out first.
    pub fn replace_kept_version(&self, doc: &agency_proto::org::SignedOrg) {
        let kept = self
            .data_dir()
            .join("orgs")
            .join(format!("{}.history", doc.body.org))
            .join(format!("{:06}.json", doc.body.version));
        let _ = std::fs::remove_file(kept);
        self.node.store().save_org(doc).unwrap();
    }

    /// Describes the plugins of `config.json`, as `agency serve` does before it listens.
    pub async fn describe_plugins(&self) -> anyhow::Result<()> {
        self.opened.describe_plugins().await
    }

    pub async fn read_plugins(&self) -> usize {
        self.opened.read_plugins().await.unwrap()
    }

    /// Starts the plugin reads that are due, each as a task of its own, as `agency serve` does, and answers how many it
    /// started.
    pub fn start_due_plugin_reads(&self) -> usize {
        self.opened.start_due_plugin_reads().unwrap()
    }

    /// Starts the loop that starts the due reads, as `agency serve` does.
    pub fn start_plugin_reads(&self) {
        self.opened.start_plugin_reads();
    }

    /// The node's HTTP app, to call without a socket (with a chosen peer address).
    pub fn app(&self) -> axum::Router {
        self.opened
            .app_with(self.port, TOKEN.into(), Arc::new(TestWeb))
            .unwrap()
    }

    pub async fn start(&mut self) {
        let listening = self.listening.take().unwrap_or_else(|| self.held.listen());
        // Keep a copy of the socket for `pause`, so that the node serves on the same one when it starts again.
        self.listening = Some(listening.try_clone().unwrap());
        let listener = TcpListener::from_std(listening).unwrap();
        let app = self
            .opened
            .app_with(self.port, TOKEN.into(), Arc::new(TestWeb))
            .unwrap();
        let service = app.into_make_service_with_connect_info::<std::net::SocketAddr>();
        self.server = Some(tokio::spawn(async move {
            axum::serve(listener, service).await.unwrap()
        }));
    }

    /// Stops serving and closes the node's socket: what a node that is down looks like (a connection is refused). The
    /// port stays taken, so `start` serves on it again, however many tests open ports meanwhile.
    pub async fn stop(&mut self) {
        self.pause().await;
        self.listening = None;
    }

    /// Stops serving and keeps the socket, so that `start` serves on it again: connections wait in its queue meanwhile.
    pub async fn pause(&mut self) {
        if let Some(server) = self.server.take() {
            server.abort();
            let _ = server.await;
        }
    }

    /// A listener on the port of a stopped node, for a stand-in peer that answers in its place.
    pub fn stand_in(&self) -> TcpListener {
        TcpListener::from_std(self.held.listen()).unwrap()
    }

    /// Serves again from the start, on the same port, for a change of the node's configuration to take effect.
    pub async fn restart(&mut self) {
        self.pause().await;
        self.start().await;
    }
}

pub async fn node(account: &str, runtime: Arc<dyn TeamRuntime>) -> Running {
    node_with(account, runtime, None).await
}

/// A node whose Access certs come from `certs` instead of Cloudflare.
pub async fn node_with(
    account: &str,
    runtime: Arc<dyn TeamRuntime>,
    certs: Option<Arc<dyn CertSource>>,
) -> Running {
    node_from(account, runtime, certs, None, false, true, None).await
}

/// `node_with`, with plugins built into the node and where their keys come from.
pub async fn node_with_certs_and_built_ins(
    account: &str,
    runtime: Arc<dyn TeamRuntime>,
    certs: Option<Arc<dyn CertSource>>,
    built_in_plugins: BuiltInPlugins,
) -> Running {
    node_from(
        account,
        runtime,
        certs,
        None,
        false,
        true,
        Some(built_in_plugins),
    )
    .await
}

/// A node with `built_ins` built into it, whose plugins' keys come from `environment`.
pub async fn node_with_built_ins(
    account: &str,
    runtime: Arc<dyn TeamRuntime>,
    built_ins: Vec<Arc<dyn agency_core::ports::BuiltInPlugin>>,
    environment: agency_adapters::plugin_runner::SharedEnvironment,
) -> Running {
    let plugins = Some((built_ins, environment));
    node_from(account, runtime, None, None, false, true, plugins).await
}

/// A node whose configuration does not allow local origins (`federation.allowLocalOrigins`), as a node on the public
/// internet is: it neither takes a team at a loopback address nor connects to one.
pub async fn node_on_the_public_internet(account: &str, runtime: Arc<dyn TeamRuntime>) -> Running {
    node_from(account, runtime, None, None, false, false, None).await
}

/// A node that reads GitHub through the cache the real node has (what was read is served while it is read
/// again; a read that takes too long is left going), with `delivery` as the source behind it.
pub async fn node_reading_through_the_cache(
    account: &str,
    runtime: Arc<dyn TeamRuntime>,
) -> Running {
    node_from(account, runtime, None, None, true, true, None).await
}

/// Plugins built into a test's node and where their keys come from.
pub type BuiltInPlugins = (
    Vec<Arc<dyn agency_core::ports::BuiltInPlugin>>,
    agency_adapters::plugin_runner::SharedEnvironment,
);

/// What makes a node the same on every run: its account key comes from `seed` and its random values count up, so
/// keys, signatures and ids repeat. A node `known_as` a URL keeps that URL, and so the documents that hold it, the
/// same on every run, while it listens on a port the system hands out: the nodes `reaching` names are connected
/// to where they listen (`PeerRoutes`).
struct Seeded {
    seed: u8,
    known_as: Option<String>,
    reaching: Vec<(String, String)>,
}

/// A node that is the same on every run (`Seeded`), at the URL of the port it listens on.
pub async fn seeded_node(account: &str, runtime: Arc<dyn TeamRuntime>, seed: u8) -> Running {
    let seeded = Seeded {
        seed,
        known_as: None,
        reaching: Vec::new(),
    };
    node_from(account, runtime, None, Some(seeded), false, true, None).await
}

/// A node that is the same on every run (`Seeded`), known as `url` whatever port it listens on.
pub async fn seeded_node_known_as(
    account: &str,
    runtime: Arc<dyn TeamRuntime>,
    seed: u8,
    url: &str,
) -> Running {
    let seeded = Seeded {
        seed,
        known_as: Some(url.into()),
        reaching: Vec::new(),
    };
    node_from(account, runtime, None, Some(seeded), false, true, None).await
}

/// A node that is the same on every run (`Seeded`), known as `url`, which reaches each of `others` where it listens.
pub async fn seeded_node_reaching(
    account: &str,
    runtime: Arc<dyn TeamRuntime>,
    seed: u8,
    url: &str,
    others: &[&Running],
) -> Running {
    let seeded = Seeded {
        seed,
        known_as: Some(url.into()),
        reaching: others.iter().map(|other| other.reached_at()).collect(),
    };
    node_from(account, runtime, None, Some(seeded), false, true, None).await
}

async fn node_from(
    account: &str,
    runtime: Arc<dyn TeamRuntime>,
    certs: Option<Arc<dyn CertSource>>,
    seeded: Option<Seeded>,
    through_the_cache: bool,
    allows_local_origins: bool,
    built_in_plugins: Option<BuiltInPlugins>,
) -> Running {
    node_trying_the_versions_for(
        account,
        runtime,
        certs,
        seeded,
        through_the_cache,
        allows_local_origins,
        built_in_plugins,
        None,
    )
    .await
}

/// `node_from`, whose try on the lock of an org's versions lasts `versions_try` (the node's own two seconds when
/// none).
#[allow(clippy::too_many_arguments)]
async fn node_trying_the_versions_for(
    account: &str,
    runtime: Arc<dyn TeamRuntime>,
    certs: Option<Arc<dyn CertSource>>,
    seeded: Option<Seeded>,
    through_the_cache: bool,
    allows_local_origins: bool,
    built_in_plugins: Option<BuiltInPlugins>,
    versions_try: Option<std::time::Duration>,
) -> Running {
    let dir = TempDir::new().unwrap();
    let held = port::HeldPort::take();
    let port = held.number();
    let seed = seeded.as_ref().map(|seeded| seeded.seed);
    let listens_at = format!("http://127.0.0.1:{port}");
    let known_as = seeded.as_ref().and_then(|seeded| seeded.known_as.clone());
    let peers_reached_at: Vec<_> = seeded
        .iter()
        .flat_map(|seeded| seeded.reaching.iter().cloned())
        .collect();
    let data = DataDir::new(dir.path().join("node"));
    let data = versions_try.map_or(data.clone(), |limit| data.with_versions_try(limit));
    data.create_key().unwrap();
    if let Some(seed) = seed {
        let key = agency_proto::AccountKey::from_seed([seed; 32]);
        std::fs::write(data.root().join("account.key"), key.encoded() + "\n").unwrap();
    }
    let url = known_as.unwrap_or(listens_at);
    let account = Account {
        id: id(account),
        label: account.to_uppercase(),
    };
    // The test nodes run on the loopback address, where their teams are placed.
    data.save_config(
        &NodeConfig::new(url, format!("127.0.0.1:{port}"), account, "scrum").with_federation(
            if allows_local_origins {
                FederationConfig::default().with_local_origins()
            } else {
                FederationConfig::default()
            },
        ),
    )
    .unwrap();
    let clock = ManualClock::at(T0);
    let notifier = MemoryNotifier::default();
    let delivery = MemoryDelivery::default();
    let root_keys = Arc::new(seed.map_or_else(MemoryRootKeys::default, MemoryRootKeys::seeded));
    let sequencer_keys = Arc::new(agency_adapters::memory::MemorySequencerKeys::default());
    let overrides = Overrides {
        runtime: Some(runtime),
        clock: Some(Arc::new(clock.clone())),
        random: seed
            .map(|_| Arc::new(CountingRandom::default()) as Arc<dyn agency_core::ports::Random>),
        certs,
        notifier: Some(Arc::new(notifier.clone())),
        delivery: Some(if through_the_cache {
            Arc::new(agency_adapters::github::CachedDelivery::new(
                delivery.clone(),
                std::time::Duration::from_secs(600),
                std::time::Duration::from_secs(86_400),
                Arc::new(clock.clone()),
            ))
        } else {
            Arc::new(delivery.clone())
        }),
        launch: Some(Launch {
            executable: "/opt/agency/bin/agency".into(),
            data_dir: "/var/lib/agency".into(),
        }),
        root_keys: Some(root_keys.clone()),
        sequencer_keys: Some(sequencer_keys.clone()),
        peer_routes: agency_adapters::peer_routes::PeerRoutes::new(peers_reached_at),
        built_ins: built_in_plugins
            .as_ref()
            .map(|(built_ins, _)| built_ins.clone()),
        plugin_environment: built_in_plugins.map(|(_, environment)| environment),
    };
    let opened = agency_node::open(data, overrides).unwrap();
    let mut running = Running {
        node: opened.node.clone(),
        clock,
        notifier,
        delivery,
        root_keys,
        sequencer_keys,
        opened,
        port,
        held,
        listening: None,
        server: None,
        _dir: dir,
    };
    running.start().await;
    running
}

/// `alice`, whose node tries the lock of an org's versions for `versions_try`: a join or a version that waits on a
/// command that holds the lock goes on waiting for as long as the command holds it.
pub async fn alice_trying_the_versions_for(
    versions_try: std::time::Duration,
) -> (Running, Arc<Mutex<MemoryRuntimeState>>) {
    let (runtime, memory) = memory_runtime();
    let running = node_trying_the_versions_for(
        "alice",
        runtime,
        None,
        None,
        false,
        true,
        None,
        Some(versions_try),
    )
    .await;
    (alice_on(running, &memory), memory)
}

/// alice's node: holds the root key of org acme and hosts team app, which has a waiting request r-1.
pub async fn alice() -> (Running, Arc<Mutex<MemoryRuntimeState>>) {
    let (runtime, memory) = memory_runtime();
    let running = node("alice", runtime).await;
    (alice_on(running, &memory), memory)
}

/// Sets up alice's org and team on `running`, whose runtime keeps its requests in `memory`.
pub fn alice_on(running: Running, memory: &Arc<Mutex<MemoryRuntimeState>>) -> Running {
    memory
        .lock()
        .unwrap()
        .requests
        .push(("r-1".into(), "Make a key?".into()));
    let node = &running.node;
    orgs::create(node, id("acme"), "Acme".into()).unwrap();
    orgs::add_team(
        node,
        &id("acme"),
        TeamPlace::new(id("app"), "app", running.node.config().url.clone()),
    )
    .unwrap();
    node.update_config(|config| {
        let runtime = RuntimeCommand::of(vec!["/nonexistent".into()]);
        config
            .teams
            .push(HostedTeam::new(id("acme"), id("app"), id("alice"), runtime))
    })
    .unwrap();
    running
}

/// As `alice`, but the org's definition has placed the team at `place` from its first version: alice's node hosts it in
/// its configuration while no version ever placed it on this node (a definition that lags behind the node's setup).
pub async fn alice_placed_elsewhere(place: &str) -> (Running, Arc<Mutex<MemoryRuntimeState>>) {
    let (runtime, memory) = memory_runtime();
    let running = node("alice", runtime).await;
    memory
        .lock()
        .unwrap()
        .requests
        .push(("r-1".into(), "Make a key?".into()));
    let node = &running.node;
    orgs::create(node, id("acme"), "Acme".into()).unwrap();
    orgs::add_team(
        node,
        &id("acme"),
        TeamPlace::new(id("app"), "app", place.to_owned()),
    )
    .unwrap();
    node.update_config(|config| {
        let runtime = RuntimeCommand::of(vec!["/nonexistent".into()]);
        config
            .teams
            .push(HostedTeam::new(id("acme"), id("app"), id("alice"), runtime))
    })
    .unwrap();
    (running, memory)
}

/// Makes bob the one to decide `request` in alice's team: he is the runtime name `reviewer` there, and
/// the request is addressed to that name. Only a request's addressee decides it.
pub fn for_bob(alice: &Running, memory: &Arc<Mutex<MemoryRuntimeState>>, request: &str) {
    alice
        .node
        .update_config(|config| {
            config.teams[0].people.insert("reviewer".into(), id("bob"));
        })
        .unwrap();
    let mut state = memory.lock().unwrap();
    state.to.insert(request.into(), "reviewer".into());
}

pub async fn joined_bob(alice: &Running) -> Running {
    joined(alice, node("bob", memory_runtime().0).await).await
}

/// `bob` after joining alice's org acme as a member.
pub async fn joined(alice: &Running, bob: Running) -> Running {
    let link = invites::invite(&alice.node, &id("acme"), None, Role::Member).unwrap();
    let joined = join(&bob.node, &link, |definition| definition.label == "Acme")
        .await
        .unwrap();
    let agency_core::invites::Joined::Member(doc) = joined else {
        panic!("the join was held: {joined:?}")
    };
    assert!(doc.body.member(&id("bob")).is_some());
    bob
}

pub fn answer(choice: &str) -> Payload {
    Payload {
        text: String::new(),
        choice: Some(choice.into()),
        seen: None,
    }
}

/// A request to a node's Client API, sent from loopback with its local `Host`.
pub fn get(running: &Running, path: &str) -> RequestBuilder {
    Client::new().get(format!("{}{path}", running.url()))
}

pub fn post(running: &Running, path: &str, body: &Value) -> RequestBuilder {
    Client::new()
        .post(format!("{}{path}", running.url()))
        .json(body)
}

pub async fn body(response: Response) -> (StatusCode, Value) {
    let status = response.status();
    (status, response.json().await.unwrap_or(Value::Null))
}

/// Adds a first device for the node's account, as `agency device-add` does, and returns its key.
pub async fn device(running: &Running) -> agency_proto::AccountKey {
    let key = agency_proto::AccountKey::generate();
    let added = agency_core::devices::add_device(&running.node, "Test", &key.public(), None)
        .await
        .unwrap();
    assert!(
        added
            .iter()
            .all(|(_, outcome)| matches!(outcome, agency_core::devices::Added::Done(_))),
        "{added:?}"
    );
    key
}

/// Decides in acme/app as the node's account, signed by its device `key`.
pub async fn decide_as(
    running: &Running,
    key: &agency_proto::AccountKey,
    target: &str,
    payload: Payload,
) -> agency_core::Result<agency_core::decisions::Decided> {
    let device = key.public().device_id();
    let signer = agency_core::devices::DeviceSigner { id: &device, key };
    let (org, team) = (id("acme"), id("app"));
    agency_core::signed_decisions::decide_with_device(
        &running.node,
        signer,
        &org,
        &team,
        agency_proto::EnvelopeKind::Answer,
        target.into(),
        payload,
    )
    .await
}

static NEXT_ENVELOPE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);

/// An answer to `target` in acme/app by the node's account, signed by its device `key`, made now.
pub fn signed_answer(
    running: &Running,
    key: &agency_proto::AccountKey,
    target: &str,
    choice: &str,
) -> agency_proto::Signed<agency_proto::Envelope> {
    sign_answer(running, key, target, answer(choice))
}

/// `signed_answer` with any payload.
pub fn sign_answer(
    running: &Running,
    key: &agency_proto::AccountKey,
    target: &str,
    payload: Payload,
) -> agency_proto::Signed<agency_proto::Envelope> {
    let next = NEXT_ENVELOPE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let envelope = agency_proto::EnvelopeId::from_bytes([next; 16]);
    sign_answer_as(running, key, target, payload, envelope)
}

/// `sign_answer` with the id the caller chooses, for an answer that is the same on every run (and in runs at once,
/// which share the count `sign_answer` takes its ids from).
pub fn sign_answer_as(
    running: &Running,
    key: &agency_proto::AccountKey,
    target: &str,
    payload: Payload,
    envelope: agency_proto::EnvelopeId,
) -> agency_proto::Signed<agency_proto::Envelope> {
    let body = agency_proto::Envelope {
        id: envelope,
        kind: agency_proto::EnvelopeKind::Answer,
        org: id("acme"),
        team: id("app"),
        target: target.into(),
        payload,
        account: running.node.account(),
        at: running.node.now_text(),
    };
    agency_proto::Signed::sign(
        agency_proto::Kind::Envelope,
        body,
        key.public().device_id(),
        key,
    )
    .unwrap()
}

/// The Client API path for device-signed decisions in acme/app.
pub const ENVELOPES: &str = "/api/orgs/acme/teams/app/envelopes";

/// Makes alice's team `acme/app` read its delivery numbers from `acme/app` on the GitHub host `host`.
pub fn read_delivery_on(alice: &Running, host: &str) {
    alice
        .node
        .update_config(|config| {
            let at = config
                .teams
                .iter()
                .position(|team| team.team == id("app"))
                .expect("alice hosts acme/app");
            let team = config.teams.remove(at);
            config
                .teams
                .insert(at, team.with_delivery_on(host, vec!["acme/app".into()]));
        })
        .unwrap();
}

/// The `agency` binary on the data directory `dir`, with a configuration of its own beside `dir`
/// (`XDG_CONFIG_HOME`), so that what a command keeps there, such as an org's root key, never goes into the
/// configuration of the account the tests run as. Every test that runs the binary starts it here
/// (`binary_keeps_to_test_dirs.rs`).
/// The node `agency init` made in `dir` takes and writes teams at loopback addresses, where these tests place them.
pub fn allow_local_origins(dir: &std::path::Path) {
    let data = DataDir::new(dir.to_owned());
    let config = data.load_config().unwrap();
    let federation = config.federation.clone().with_local_origins();
    data.save_config(&config.with_federation(federation))
        .unwrap();
}

/// The `agency` binary for `agency page-check` alone, which reads a page from its stdin, writes findings to its
/// stdout and writes no file: it has no configuration to keep in a test's directory. Every other command starts
/// through `agency_in`.
pub fn page_check_program() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_BIN_EXE_agency"))
}

pub fn agency_in(dir: &std::path::Path) -> std::process::Command {
    let name = dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_agency"));
    command
        .env(
            "XDG_CONFIG_HOME",
            dir.with_file_name(format!("{name}-config")),
        )
        .arg("--dir")
        .arg(dir);
    command
}

/// Signs a version of `org` in units with what `edit` writes. An org not in units yet is moved first, in a version
/// of its own: no node takes the move with anything else in it.
pub fn amend_in_units(
    node: &agency_core::node::Node,
    org: &str,
    edit: impl FnOnce(&mut agency_proto::org::OrgDefinition),
) {
    let org = id(org);
    if !node
        .store()
        .load_org(&org)
        .unwrap()
        .unwrap()
        .body
        .is_in_units()
    {
        agency_core::units::org_shape(node, &org).unwrap();
    }
    agency_core::orgs::amend(node, &org, |body| {
        edit(body);
        Ok(())
    })
    .unwrap();
}

/// Writes the org as its root signs it when it moves it to units: the next version of what `alice` has, with
/// `units` and `agents` (JSON, as the definition writes them), each person in the unit `places` gives for their
/// id (`elsewhere` for the others) and each seat in `elsewhere`. Every other word of the definition stays. It
/// goes to the store as it is: the other nodes do not take a definition in units yet.
pub fn put_org_in_units(
    alice: &Running,
    units: Value,
    agents: Value,
    places: &[(&str, &str)],
    elsewhere: &str,
) {
    use agency_proto::org::OrgDefinition;
    let current = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let mut body = serde_json::to_value(&current.body).unwrap();
    let object = body.as_object_mut().unwrap();
    object.remove("departments");
    object.remove("teams");
    object.insert("shape".into(), serde_json::json!(2));
    object.insert("units".into(), units);
    object.insert("agents".into(), agents);
    for person in object["people"].as_array_mut().unwrap() {
        // An account that only hosts teams, named `*-node`, has no unit and is marked as one.
        if person["id"].as_str().unwrap().ends_with("-node") {
            person.as_object_mut().unwrap().remove("department");
            person["kind"] = serde_json::json!("node");
            continue;
        }
        let unit = places
            .iter()
            .find(|(who, _)| *who == person["id"].as_str().unwrap())
            .map_or(elsewhere, |(_, unit)| *unit);
        person.as_object_mut().unwrap().remove("department");
        person["unit"] = serde_json::json!(unit);
    }
    for seat in object
        .get_mut("seats")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        seat.as_object_mut().unwrap().remove("department");
        seat["unit"] = serde_json::json!(elsewhere);
    }
    object["version"] = serde_json::json!(current.body.version + 1);
    object["prev"] = serde_json::json!(current.digest());
    let moved: OrgDefinition = serde_json::from_value(body).unwrap();
    let signed = agency_proto::Signed::sign(
        agency_proto::Kind::Org,
        moved,
        id("alice"),
        alice.node.key(),
    )
    .unwrap();
    alice.node.store().save_org(&signed).unwrap();
}

/// Adds a device of the node's account whose key the hardware keeps, as the phone's app adds one, and signs the change
/// the root holds for it (a key held apart from files waits for the root's presence, RED-55): a device that answers in
/// words, which a team takes only from a custody it takes messages from (agency#3526).
pub async fn hardware_device_with(
    running: &Running,
    label: &str,
    public_key: &agency_proto::PublicKey,
) {
    let added = agency_core::devices::add_device_kept(
        &running.node,
        label,
        public_key,
        Some(agency_proto::Custody::Hardware),
        None,
    )
    .await
    .unwrap();
    let held = agency_core::pending_root::waiting(&running.node).unwrap();
    running.root_keys.ask_presence(true);
    for (org, _) in &added {
        let ids: Vec<String> = held
            .iter()
            .filter(|one| &one.org == org)
            .map(|one| one.id.clone())
            .collect();
        if !ids.is_empty() {
            agency_core::pending_root::sign_held(&running.node, org, &ids)
                .await
                .unwrap();
        }
    }
    running.root_keys.ask_presence(false);
}

/// `hardware_device_with` a new key, which it returns.
pub async fn hardware_device(running: &Running) -> agency_proto::AccountKey {
    let key = agency_proto::AccountKey::generate();
    hardware_device_with(running, "Phone", &key.public()).await;
    key
}
