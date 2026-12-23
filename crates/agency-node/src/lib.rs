//! Agency's node: wires agency-core to its adapters. One node runs per machine; it serves the teams it
//! hosts, keeps replicas of teams on other nodes, sends signed decisions through its outbox, and serves
//! the web client with its Client API.
pub mod background;
mod bound_node;
pub mod budget;
pub mod build_info;
pub mod conversation_reads;
pub mod delivery_days_source;
pub mod development_source;
pub mod device_reset_flow;
pub mod export;
pub mod mcp;
pub mod node_numbers_source;
pub mod page_check;
pub mod passphrase_prompt;
pub mod plan_suggest;
pub mod progress_table;
pub mod runtime_proof;
pub mod said_once;
pub mod store_files;
use agency_adapters::access::{
    check_config, is_valid_config, CertSource, HttpCerts, Provider, SignInVerifier,
};
use agency_adapters::apns::{Apns, ApnsHosts};
use agency_adapters::client_api::{self, Assets, ClientApi};
use agency_adapters::files::DataDir;
use agency_adapters::funding::UsageFiles;
use agency_adapters::github::{CachedDelivery, GhCli, GithubDelivery};
#[cfg(target_os = "macos")]
use agency_adapters::keychain_root_keys::KeychainRootKeys;
use agency_adapters::launch::Launch;
use agency_adapters::logging::Logger;
use agency_adapters::memory::NoNotifier;
use agency_adapters::metrics::calls::{TimedGh, TimedNotifier, TimedPeers, TimedRuntime};
use agency_adapters::metrics::serve::record_request;
use agency_adapters::metrics::Recorder;
use agency_adapters::peers::HttpPeers;
use agency_adapters::plugin_runner::{BuiltInRunner, CommandPlugins, Plugins, SharedEnvironment};
use agency_adapters::refusal_log::RefusalLog;
use agency_adapters::root_keys::FileRootKeys;
use agency_adapters::runtime::{CommandRuntime, NodeProver};
use agency_adapters::runtime_releases::ReleaseLog;
use agency_adapters::server;
use agency_adapters::system::{OsRandom, SystemClock, TokioWriteLock};
use agency_adapters::usage_collector;
use agency_adapters::web_push::{WebPush, WithWebPush};
use agency_adapters::{app_links, handoff};
use agency_core::config::{AccessConfig, NodeConfig, RootKeyStore};
use agency_core::delivery::Period;
use agency_core::logging_config::LogLevel;
use agency_core::ports::ConfigStore as _;
use agency_core::ports::{Clock, DeliverySource, Notifier, Random, RootKeys, TeamRuntime};
use agency_core::{Node, Ports};
use axum::Router;
use std::borrow::Cow;
use std::sync::Arc;

/// How long what GitHub said is kept, so that reading a screen does not spend GitHub's rate limit.
/// How long what was read from GitHub is served as it is, and how long after that it is still served while a
/// read replaces it. A screen can show numbers that old, since the answer says when they were read (`readAt`);
/// what writes from them must not: the KPI connectors write a day only when it ended before the read
/// (`DeliveryFacts::age`), and leave the rest for a pass that reads again.
const DELIVERY_FRESH: std::time::Duration = std::time::Duration::from_secs(600);
const DELIVERY_STALE: std::time::Duration = std::time::Duration::from_secs(24 * 3600);

/// Ports to use instead of the real ones (tests).
#[derive(Default)]
pub struct Overrides {
    pub runtime: Option<Arc<dyn TeamRuntime>>,
    pub clock: Option<Arc<dyn Clock>>,
    pub random: Option<Arc<dyn Random>>,
    pub certs: Option<Arc<dyn CertSource>>,
    pub notifier: Option<Arc<dyn Notifier>>,
    pub delivery: Option<Arc<dyn DeliverySource>>,
    /// The program and data directory a client tells the owner to run (default: this process).
    pub launch: Option<Launch>,
    /// Where the org root keys this node holds are kept (default: files outside the data directory).
    pub root_keys: Option<Arc<dyn RootKeys>>,
    /// Where the orgs' sequencer keys are kept (default: the login keychain on macOS, files of their own elsewhere, apart from the root keys).
    pub sequencer_keys: Option<Arc<dyn agency_core::ports::SequencerKeys>>,
    /// Where to connect for the nodes a test names (`PeerRoutes`; none outside the node's tests).
    pub peer_routes: agency_adapters::peer_routes::PeerRoutes,
    /// The plugins built into the node (default: those of the release; a test's own, which are the only ones a test of
    /// the mechanism has).
    pub built_ins: Option<Vec<Arc<dyn agency_core::ports::BuiltInPlugin>>>,
    /// Where the plugins' keys come from (default: the node's process's environment variables; a test's own).
    pub plugin_environment: Option<SharedEnvironment>,
}

/// The runner of every plugin: the commands of `config.json` and the plugins built into the node, with their keys from
/// one source.
fn plugin_runner(
    data_dir: &std::path::Path,
    logger: &Logger,
    built_ins: agency_core::plugins::built_in::BuiltIns,
    environment: Option<SharedEnvironment>,
) -> Plugins {
    let environment: SharedEnvironment =
        environment.unwrap_or_else(|| Arc::new(|name| std::env::var(name).ok()));
    let for_commands = Arc::clone(&environment);
    let commands = CommandPlugins::new(data_dir, logger.sink(LogLevel::Warn, "plugins"))
        .with_environment(Box::new(move |name| for_commands(name)));
    let in_process = BuiltInRunner::new(
        built_ins,
        environment,
        logger.sink(LogLevel::Warn, "plugins"),
    );
    Plugins::new(commands, in_process)
}

/// The store of org root keys the configuration names.
fn root_keys(store: RootKeyStore) -> anyhow::Result<Arc<dyn RootKeys>> {
    match store {
        RootKeyStore::Files => Ok(Arc::new(
            FileRootKeys::at_default_dir().asking(Arc::new(passphrase_prompt::TerminalPassphrases)),
        )),
        #[cfg(target_os = "macos")]
        RootKeyStore::Keychain => Ok(Arc::new(KeychainRootKeys::login())),
        #[cfg(not(target_os = "macos"))]
        RootKeyStore::Keychain => {
            anyhow::bail!("rootKeys \"keychain\" is only for macOS; use \"files\"")
        }
    }
}

/// APNs when the node has a push setting whose key can be read; otherwise nothing is sent to tokens.
fn token_notifier(
    config: &NodeConfig,
    clock: Arc<dyn Clock>,
    logger: &Logger,
    recorder: &Recorder,
) -> Arc<dyn Notifier> {
    let Some(push) = config.push.clone() else {
        return Arc::new(NoNotifier);
    };
    match Apns::new(push, ApnsHosts::default(), clock) {
        Ok(apns) => Arc::new(TimedNotifier::apns(
            apns.with_node_id(agency_proto::client::node_id(&config.url)),
            recorder.clone(),
        )),
        Err(error) => {
            logger.warn("push", &format!("push notifications are off: {error}"));
            Arc::new(NoNotifier)
        }
    }
}

/// The contact a push service may reach this node's operator at, when the configuration names none: the
/// node's public host name, else its origin.
fn web_push_subject(config: &NodeConfig) -> String {
    match config.public_host() {
        Some(host) => format!("https://{host}"),
        None => config.url.clone(),
    }
}

/// What to tell the operator when the contact sent to push services is not one they accept: without
/// `webPush.subject` and without `access`, it is the node's own origin, which on a machine's own address is
/// `http://127.0.0.1:...`, and Apple's push service refuses a contact that is not `https` or `mailto:`.
pub fn web_push_subject_warning(config: &NodeConfig) -> Option<String> {
    let has_own = config
        .web_push
        .as_ref()
        .is_some_and(|web| web.subject.is_some());
    (!has_own && !web_push_subject(config).starts_with("https://")).then(|| {
        "web push has no contact for push services that is https; set webPush.subject to a mailto: address (Apple refuses the node's http address)".to_owned()
    })
}

/// The node's notifier: APNs for tokens, and, with a `webPush` setting, browsers' push services for
/// subscriptions (the VAPID key is made in the data directory on first use).
fn notifier(
    config: &NodeConfig,
    data_dir: &std::path::Path,
    clock: Arc<dyn Clock>,
    logger: &Logger,
    recorder: &Recorder,
) -> Arc<dyn Notifier> {
    let tokens = token_notifier(config, clock.clone(), logger, recorder);
    let Some(web_config) = &config.web_push else {
        return tokens;
    };
    let key_path = data_dir.join("web-push-vapid.key");
    if let Err(error) = web_config.check() {
        logger.warn("push", &format!("web push is off: {error}"));
        return tokens;
    }
    if let Some(warning) = web_push_subject_warning(config) {
        logger.warn("push", &warning);
    }
    match WebPush::new(web_config, web_push_subject(config), &key_path, clock) {
        Ok(web) => Arc::new(TimedNotifier::web_push(
            WithWebPush { tokens, web },
            recorder.clone(),
        )),
        Err(error) => {
            logger.warn("push", &format!("web push is off: {error}"));
            tokens
        }
    }
}

/// The node and the parts its HTTP server needs.
pub struct Opened {
    pub node: Arc<Node>,
    data_dir: std::path::PathBuf,
    clock: Arc<dyn Clock>,
    random: Arc<dyn Random>,
    certs: Option<Arc<dyn CertSource>>,
    launch: Option<Launch>,
    logger: Logger,
    recorder: Recorder,
    /// Runs the commands of `plugins` of `config.json`, one plugin at a time and a few at once.
    plugins: Arc<Plugins>,
}

/// A node signs people in from outside in one way, `access` or `oidc`, never both, and with a setting that is
/// well formed: a typo there would otherwise leave the node running with outside requests refused and nothing
/// but a log line to say why.
fn check_sign_in(config: &NodeConfig) -> Result<(), String> {
    match (&config.access, &config.oidc) {
        (Some(_), Some(_)) => Err(
            "access and oidc are both set: a node signs people in from outside through one of them"
                .into(),
        ),
        (Some(access), None) => check_config(access),
        (None, Some(oidc)) => oidc.check(),
        (None, None) => Ok(()),
    }
}

/// Opens the node whose configuration and account key live in `data`.
pub fn open(data: DataDir, overrides: Overrides) -> anyhow::Result<Opened> {
    data.check_format()?;
    let key = data.load_key()?;
    let data_dir = data.root().to_owned();
    let launch = overrides.launch.or_else(|| Launch::of_process(&data_dir));
    let clock = overrides.clock.unwrap_or_else(|| Arc::new(SystemClock));
    let random = overrides.random.unwrap_or_else(|| Arc::new(OsRandom));
    let config = data.load_config()?;
    data.ensure_format()?;
    config.logging.check().map_err(anyhow::Error::msg)?;
    config.metrics.check().map_err(anyhow::Error::msg)?;
    config.audit.check().map_err(anyhow::Error::msg)?;
    config.oldest_app.check().map_err(anyhow::Error::msg)?;
    config.progress.check().map_err(anyhow::Error::msg)?;
    check_sign_in(&config).map_err(anyhow::Error::msg)?;
    config
        .outcomes
        .check(&config.teams)
        .map_err(anyhow::Error::msg)?;
    for (index, team) in config.teams.iter().enumerate() {
        if let Some(delivery) = &team.delivery {
            delivery
                .check(&format!("teams[{index}].delivery"))
                .map_err(anyhow::Error::msg)?;
        }
    }
    config
        .federation
        .check(&config.url)
        .map_err(anyhow::Error::msg)?;
    let development = Arc::new(development_source::NodeDevelopment::default());
    let delivery_days = Arc::new(delivery_days_source::NodeDeliveryDays::default());
    let node_numbers = Arc::new(node_numbers_source::NodeNumbers::default());
    let built_ins = agency_core::plugins::built_in::BuiltIns::new(
        overrides.built_ins.clone().unwrap_or_else(|| {
            agency_adapters::built_in_plugins::of_the_release(
                &agency_core::plugins::built_in::ReleaseContext::new()
                    .with_development(development.clone())
                    .with_delivery_days(delivery_days.clone())
                    .with_node_numbers(node_numbers.clone()),
            )
        }),
    );
    agency_core::config::check_plugins(config.plugins(), &built_ins).map_err(anyhow::Error::msg)?;
    let logger = Logger::open(data_dir.join("logs"), config.logging.clone(), clock.clone());
    let recorder = Recorder::new(data_dir.join("metrics"), clock.clone());
    let notifier = match overrides.notifier {
        Some(notifier) => notifier,
        None => notifier(&config, &data_dir, clock.clone(), &logger, &recorder),
    };
    let served = served_at_start(&data, &config);
    let release_log = ReleaseLog::new(
        &data,
        clock.clone(),
        served.teams.iter().map(|team| (&team.org, &team.team)),
    );
    let ports = Ports {
        store: Arc::new(data),
        peers: Arc::new(TimedPeers::new(
            HttpPeers::new(config.federation.allow_local_origins)?.routed(overrides.peer_routes),
            recorder.clone(),
            agency_adapters::peers::TIMEOUT,
        )),
        runtime: Arc::new(TimedRuntime::new(
            overrides.runtime.unwrap_or_else(|| {
                Arc::new(
                    CommandRuntime::with_log(logger.sink(LogLevel::Warn, "runtime"))
                        .proving(NodeProver::new(
                            agency_proto::AccountKey::from_seed(key.seed()),
                            clock.clone(),
                            random.clone(),
                        ))
                        .recording(recorder.clone())
                        .reporting_releases(release_log),
                )
            }),
            recorder.clone(),
            agency_adapters::runtime::TIMEOUT,
        )),
        clock: clock.clone(),
        random: random.clone(),
        lock: Arc::new(TokioWriteLock::default()),
        funding: Arc::new(UsageFiles::new(data_dir.clone())),
        delivery: overrides.delivery.unwrap_or_else(|| {
            Arc::new(CachedDelivery::new(
                GithubDelivery::new(Arc::new(TimedGh::new(GhCli::default(), recorder.clone()))),
                DELIVERY_FRESH,
                DELIVERY_STALE,
                clock.clone(),
            ))
        }),
        notifier,
        journal: Arc::new(logger.clone()),
        root_keys: match overrides.root_keys {
            Some(root_keys) => root_keys,
            None => root_keys(config.root_keys)?,
        },
        sequencer_keys: overrides
            .sequencer_keys
            .unwrap_or_else(agency_adapters::sequencer_keys::default_store),
    };
    let node = Arc::new(Node::open(ports, key)?);
    if let Some(build) = build_info::build() {
        node.set_build(build);
    }
    node.set_built_ins(built_ins.clone());
    development.bind(&node);
    delivery_days.bind(&node);
    node_numbers.bind(&node);
    agency_core::connectors::check_units(&node).map_err(anyhow::Error::msg)?;
    let plugins = Arc::new(plugin_runner(
        &data_dir,
        &logger,
        built_ins,
        overrides.plugin_environment,
    ));
    Ok(Opened {
        node,
        data_dir,
        clock,
        random,
        certs: overrides.certs,
        launch,
        logger,
        recorder,
        plugins,
    })
}

/// How long the delivery connectors wait before looking again at a day that is not settled.
const CONNECTOR_RETRY: std::time::Duration = std::time::Duration::from_secs(600);
/// How long after a pass of plugin reads the node looks again for one that is due. Every attachment is read at most
/// every 300 seconds, so this is how late a due read may start.
const PLUGIN_TICK: std::time::Duration = std::time::Duration::from_secs(10);

/// The built web client (`web/dist`), embedded at compile time. Empty when it was not built.
#[derive(rust_embed::RustEmbed)]
#[folder = "../../web/dist"]
#[allow_missing = true]
struct WebDist;

struct EmbeddedWeb;

impl Assets for EmbeddedWeb {
    fn get(&self, path: &str) -> Option<Cow<'static, [u8]>> {
        WebDist::get(path).map(|file| file.data)
    }
}

impl Opened {
    /// The node's log.
    pub fn logger(&self) -> &Logger {
        &self.logger
    }

    /// Describes every plugin of `config.json` (see `agency_core::plugins::describe_all`). `Err` names the entry whose
    /// settings its plugin does not take, and then the node does not start.
    pub async fn describe_plugins(&self) -> anyhow::Result<()> {
        agency_core::plugins::describe_all(&self.node, self.plugins.as_ref())
            .await
            .map_err(anyhow::Error::msg)
    }

    /// Reads every plugin attachment that is due (see `agency_core::plugins::read_due`), to its end, and answers how
    /// many it read.
    pub async fn read_plugins(&self) -> agency_core::error::Result<usize> {
        let runner: Arc<dyn agency_core::ports::PluginRunner> = self.plugins.clone();
        agency_core::plugins::read_due(&self.node, &runner).await
    }

    /// Starts a read of each plugin attachment that is due and not being read, each as a task of its own (see
    /// `agency_core::plugins::start_due`), and answers how many it started. A read that cannot keep what it read is
    /// said in the log.
    pub fn start_due_plugin_reads(&self) -> agency_core::error::Result<usize> {
        let runner: Arc<dyn agency_core::ports::PluginRunner> = self.plugins.clone();
        let log = Arc::new(self.logger.sink(LogLevel::Warn, "plugins"));
        spawn_due_plugin_reads(&self.node, &runner, &log)
    }

    /// Starts the reads that are due, `PLUGIN_TICK` apart, without waiting for those started before: a slow plugin
    /// holds back only its own attachments. A pass that cannot read the switches and attachments is said in the log
    /// once, until one can again.
    pub fn start_plugin_reads(&self) {
        let node = Arc::clone(&self.node);
        let runner: Arc<dyn agency_core::ports::PluginRunner> = self.plugins.clone();
        let log = Arc::new(self.logger.sink(LogLevel::Warn, "plugins"));
        tokio::spawn(async move {
            let mut said = false;
            loop {
                match spawn_due_plugin_reads(&node, &runner, &log) {
                    Ok(_) => said = false,
                    Err(error) if !said => {
                        log(&format!("the plugins could not be read: {error}"));
                        said = true;
                    }
                    Err(_) => {}
                }
                tokio::time::sleep(PLUGIN_TICK).await;
            }
        });
    }

    /// Writes a warning to the node's log for each file of its data directory that holds a weak public key, which the
    /// node does not read (see `agency_adapters::weak_keys`).
    pub fn warn_of_weak_keys(&self) {
        for line in agency_adapters::weak_keys::lines(&self.data_dir) {
            self.logger.warn("keys", &line);
        }
    }

    /// The node's own measurements: the recorder every request is timed into.
    pub fn recorder(&self) -> &Recorder {
        &self.recorder
    }

    /// Starts reading the usage of the funding sources that have a collector, for as long as the
    /// node runs.
    pub fn start_usage_collector(&self) {
        tokio::spawn(usage_collector::run(
            self.node.clone(),
            self.data_dir.clone(),
            self.clock.clone(),
            {
                let sink = self.logger.sink(LogLevel::Warn, "usage");
                Arc::new(move |line: String| sink(&line))
            },
        ));
    }

    /// Starts entering the delivery numbers of the finished days for the KPIs the operator connected
    /// (`outcomes.connectors`), for as long as the node runs. A pass that could not read what it needed is
    /// tried again after ten minutes; one that finished is not repeated until the node's day changes.
    pub fn start_delivery_connectors(&self) {
        if self.node.config().outcomes.connectors.is_empty() {
            return;
        }
        let node = self.node.clone();
        let log = self.logger.sink(LogLevel::Warn, "outcomes");
        tokio::spawn(async move {
            let mut said = std::collections::HashSet::new();
            let mut settled = agency_core::connectors::Settled::default();
            loop {
                let today = Period::new(node.now(), node.utc_offset(), 1).last();
                if settled.is_due(&today) {
                    let pass = agency_core::connectors::write_finished_days(&node).await;
                    for line in pass.refused.iter().chain(&pass.failures) {
                        if said.insert(line.clone()) {
                            log(line);
                        }
                    }
                    settled.after(&pass, &today);
                }
                tokio::time::sleep(CONNECTOR_RETRY).await;
            }
        });
    }

    /// A fresh write token for the page: 32 random bytes as hex.
    fn new_token(&self) -> String {
        [self.random.bytes16(), self.random.bytes16()]
            .concat()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// The sign-in provider in front of the Client API: Access, else OIDC, when it is well formed. A malformed
    /// one is no provider: requests from outside are then refused.
    fn access(&self) -> anyhow::Result<Option<Arc<SignInVerifier>>> {
        let config = self.node.config();
        let provider = match (config.access, config.oidc) {
            (Some(access), _) => self.access_provider(access),
            (None, Some(oidc)) => match oidc.check() {
                Ok(()) => Some(Provider::oidc(&oidc)),
                Err(why) => {
                    self.logger.warn(
                        "access",
                        &format!("the oidc setting is malformed ({why}); requests from outside are refused"),
                    );
                    None
                }
            },
            (None, None) => None,
        };
        let Some(provider) = provider else {
            return Ok(None);
        };
        let certs = match &self.certs {
            Some(certs) => certs.clone(),
            None => Arc::new(HttpCerts::new()?),
        };
        Ok(Some(Arc::new(SignInVerifier::new(
            provider,
            certs,
            self.clock.clone(),
        ))))
    }

    fn access_provider(&self, config: AccessConfig) -> Option<Provider> {
        if !is_valid_config(&config) {
            self.logger.warn("access", "the access setting is malformed (publicHost, teamDomain, audience, ownerEmail); requests through Cloudflare are refused");
            return None;
        }
        if config.app_id.is_some() && app_links::app_id(&config).is_none() {
            self.logger.warn("access", "the access appId is malformed (<team id>.<bundle id>); the Apple app's sign-in and the app association file are off");
        }
        if config.android_app.is_some() && app_links::android_app(&config).is_none() {
            self.logger.warn("access", "the access androidApp is malformed (an application id and 1 to 8 SHA-256 certificate fingerprints as AB:CD:...); the Android app's sign-in and assetlinks.json are off");
        }
        Some(Provider::access(config))
    }

    /// The federation routes, the Client API, and the web client, for a node listening on `port`.
    /// Serve it with `into_make_service_with_connect_info::<SocketAddr>()`.
    pub fn app(&self, port: u16) -> anyhow::Result<Router> {
        self.app_with(port, self.new_token(), Arc::new(EmbeddedWeb))
    }

    /// `app` with a given write token and web client files (tests).
    pub fn app_with(
        &self,
        port: u16,
        token: String,
        assets: Arc<dyn Assets>,
    ) -> anyhow::Result<Router> {
        // A node that answers requests never waits on a command's lock of an org's versions.
        self.node.serves();
        let access = self.access()?;
        let is_public = access.is_some();
        let api = ClientApi {
            node: self.node.clone(),
            log: self.logger.sink(LogLevel::Warn, "access"),
            metrics: self.recorder.clone(),
            token,
            port,
            access,
            assets,
            launch: self.launch.clone(),
            client_notes: Default::default(),
            handoff: handoff::Codes::default(),
            claim_attempts: Default::default(),
            diagnostics: Arc::new(agency_adapters::diagnostics::FileDiagnostics::new(
                &self.data_dir,
            )),
            page_libraries: Arc::new(agency_adapters::page_libraries::Libraries::new(
                &self.data_dir,
                Arc::new(agency_adapters::page_libraries::Cdn::new(
                    agency_adapters::public_address::system_lookup(),
                )),
                self.logger.sink(LogLevel::Warn, "page-libs"),
            )),
        };
        let refusals = RefusalLog::new(self.logger.sink(LogLevel::Warn, "refused"));
        let app = server::router_with_log(self.node.clone(), refusals)
            .merge(client_api::router(Arc::new(api)))
            .layer(axum::middleware::from_fn_with_state(
                self.recorder.clone(),
                record_request,
            ))
            // Outermost, so no route, guard or measurement sees a path that could be read as another.
            .layer(axum::middleware::from_fn(
                agency_adapters::raw_path::refuse_ambiguous_paths,
            ));
        let is_https = self.node.config().url.starts_with("https://");
        Ok(if is_public {
            app.layer(axum::middleware::map_response(strict_transport))
        } else if is_https {
            app.layer(axum::middleware::from_fn(
                strict_transport_through_cloudflare,
            ))
        } else {
            app
        })
    }
}

/// HSTS for a node reached at a public host name over HTTPS: browsers then refuse plain HTTP to it for a
/// year. Without `includeSubDomains`, it says nothing about other names under the same domain.
/// Browsers ignore the header on plain HTTP, so local answers carrying it change nothing.
pub const STRICT_TRANSPORT_SECURITY: &str = "max-age=31536000";

/// HSTS for a node without an access setting whose url is HTTPS: on every answer to a request that came through
/// Cloudflare, since that is how browsers reach it at its public host name. A direct local request gets none.
async fn strict_transport_through_cloudflare(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let is_via_cloudflare = client_api::is_via_cloudflare(request.headers());
    let response = next.run(request).await;
    if is_via_cloudflare {
        strict_transport(response).await
    } else {
        response
    }
}

async fn strict_transport(mut response: axum::response::Response) -> axum::response::Response {
    response.headers_mut().insert(
        axum::http::header::STRICT_TRANSPORT_SECURITY,
        axum::http::HeaderValue::from_static(STRICT_TRANSPORT_SECURITY),
    );
    response
}

/// `start_due` of the plugin reads, each read spawned as a task of its own; answers how many it started.
fn spawn_due_plugin_reads(
    node: &Arc<Node>,
    runner: &Arc<dyn agency_core::ports::PluginRunner>,
    log: &Arc<agency_adapters::Log>,
) -> agency_core::error::Result<usize> {
    let started = agency_core::plugins::start_due(node, runner)?;
    let count = started.len();
    for read in started {
        let log = Arc::clone(log);
        tokio::spawn(async move {
            if let Err(error) = read.await {
                log(&format!("a plugin read could not be kept: {error}"));
            }
        });
    }
    Ok(count)
}

/// The teams the definitions in `data` place on a node with `config`, before the node is opened: the same answer as
/// `Node::served_teams`, for what is set up before the node exists.
fn served_at_start(
    data: &DataDir,
    config: &agency_core::config::NodeConfig,
) -> agency_core::served_teams::Served {
    use agency_core::served_teams::{decided_version, from_store, named_runtime, orgs_of, Local};
    let origin = agency_proto::client::home_node_origin(&config.url);
    let named = named_runtime(config, data);
    let local = Local::of(config, origin.as_deref(), &named);
    from_store(data, &orgs_of(config), &local, &|doc| {
        decided_version(data, doc).map(Arc::new)
    })
}
