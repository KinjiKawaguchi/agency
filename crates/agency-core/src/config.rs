//! The node's configuration (`config.json` in its data directory): its account, its URL, the teams it hosts, and the orgs it trusts.
//! The settings of each kind are in their own part and are reached from here.
mod access;
mod delivery;
mod funding;
mod plugins;
mod progress;
mod push;
mod team_parties;
mod teams;

pub use access::{AccessConfig, AndroidApp};
pub use delivery::{is_host_name, DeliveryConfig, DeliverySite};
pub use funding::{FundingConfig, Tool, UsageCollector};
pub use plugins::{
    check_plugins, PluginConfig, PluginKeyConfig, DEFAULT_TIMEOUT_SECONDS, MAX_PLUGINS,
    MAX_TIMEOUT_SECONDS,
};
pub use progress::{ProgressConfig, DEFAULT_REQUEST_LABEL};
pub use push::{PushConfig, WebPushConfig};
pub use teams::{custody_words, Account, HostedTeam, RuntimeCommand};

use crate::audit_config::AuditConfig;
use crate::federation_config::FederationConfig;
use crate::logging_config::LoggingConfig;
use crate::metrics_config::MetricsConfig;
use crate::oidc_config::OidcConfig;
use crate::outcomes_config::OutcomesConfig;
use agency_proto::Id;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A trusted org and its root key's fingerprint. A first copy of an org definition from another node is accepted only for these orgs.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrustedOrg {
    pub org: Id,
    pub root_fingerprint: String,
    /// The origin of the node that holds the root key, where device changes go. Recorded when joining
    /// through an invite, which only the root's node creates; absent for orgs this node is root of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_node: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct NodeConfig {
    /// This node's origin, where other nodes send to.
    pub url: String,
    /// The address to listen on.
    pub listen: String,
    pub account: Account,
    /// The scrum harness CLI, used by `team-add --state-dir` to build a team's runtime command.
    pub scrum: PathBuf,
    /// The command that runs a team's runtime, for every team this node serves that has no entry of its own in
    /// `teams`: `{org}` and `{team}` in its arguments and environment become the team's ids
    /// (`RuntimeCommand::for_team`). Without it, a team the definition places here and `teams` does not name is not
    /// served, and `agency status` says why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<RuntimeCommand>,
    /// The command for each kind of runtime by its name (`scrum-harness`, ...), for the teams the definition places on
    /// this node that `teams` does not name: when this node's entry in its home org (`homeOrg`, `nodes[].runtime`) names
    /// a runtime, its command here runs them in place of `runtime` (agency#4633). `{org}` and `{team}` become the team's
    /// ids, as in `runtime`. The definition chooses only among these: no word of it reaches a command.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub runtimes: std::collections::BTreeMap<String, RuntimeCommand>,
    /// This node's own entries for teams: each one's runtime and delivery, which override `runtime`, and, for a team
    /// the org's definition does not describe yet, its owner, participants and talk.
    #[serde(default)]
    pub teams: Vec<HostedTeam>,
    #[serde(default)]
    pub trusted: Vec<TrustedOrg>,
    /// The account's sources of funding, shown to clients with their usage.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub funding: Vec<FundingConfig>,
    /// Cloudflare Access in front of the Client API. Without it, the Client API answers only direct
    /// local requests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<AccessConfig>,
    /// An OpenID Connect provider in front of the Client API, in place of `access`. A node has one or neither.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oidc: Option<OidcConfig>,
    /// Apple Push Notification service, for the owner's iPhone. Without it, nothing is sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub push: Option<PushConfig>,
    /// Web Push, for the owner's browsers. Without it, the node has no subscriptions and sends nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_push: Option<WebPushConfig>,
    /// Leave every title and label out of every push notification, whichever service carries it (APNs or a
    /// browser's push service), for a node whose data must stay where it is. `push.hideTitles` has the
    /// same meaning and is still read.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hide_titles: bool,
    /// The owner's other home nodes, for their other accounts, which clients offer to switch to. The
    /// node says only where they are; it never reads or copies anything from them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub home_nodes: Vec<HomeNodeConfig>,
    /// The node's log: its level, and when its files are rotated and deleted.
    #[serde(default, skip_serializing_if = "LoggingConfig::is_default")]
    pub logging: LoggingConfig,
    /// The lasting record of the decisions this node applied to its teams: how long it is kept, and whether it holds
    /// what was said.
    #[serde(default, skip_serializing_if = "AuditConfig::is_default")]
    pub audit: AuditConfig,
    /// The node's measurements: the objectives its operator sets for how fast a group of routes should answer.
    #[serde(default, skip_serializing_if = "MetricsConfig::is_default")]
    pub metrics: MetricsConfig,
    /// The KPIs whose daily number the node works out itself, from its delivery numbers.
    #[serde(default, skip_serializing_if = "OutcomesConfig::is_default")]
    pub outcomes: OutcomesConfig,
    /// What a review of the org's progress reads from GitHub besides the teams' pull requests.
    #[serde(default, skip_serializing_if = "ProgressConfig::is_default")]
    pub progress: ProgressConfig,
    /// Where the org root keys this node holds are kept.
    #[serde(default, skip_serializing_if = "RootKeyStore::is_default")]
    pub root_keys: RootKeyStore,
    /// How the node takes the signed reads of other nodes.
    #[serde(default, skip_serializing_if = "FederationConfig::is_default")]
    pub federation: FederationConfig,
    /// Whether the Client API and the web client admit direct local requests (loopback, a local `Host`).
    /// `false` refuses every one of them with 403, for a machine that other accounts log in to: each of them
    /// reaches the loopback address as well. The federation routes answer either way.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub local_clients: bool,
    /// The oldest app release served on each platform, which discovery gives the apps (`oldestApp`). Empty, and
    /// left out, until a breaking Client API change needs a floor.
    #[serde(default, skip_serializing_if = "crate::app_floor::AppFloor::is_empty")]
    pub oldest_app: crate::app_floor::AppFloor,
    /// The plugins this node can run, in the order `GET /api/plugins` lists them. Only the machine writes them: the
    /// field is private, so outside this module the list is read through `plugins()` and built only by
    /// `with_plugins` (`docs/protocol.md`, "A plugin an agent writes").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    plugins: Vec<PluginConfig>,
    /// The orgs whose held changes this node, their root, signs on an approval from one of the owner's devices
    /// (`held_approvals`), as the owner turned it on at this node's terminal (`agency root-approvals`). Only the
    /// machine writes it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub root_approvals: Vec<Id>,
    /// The org whose definition describes this node (`nodes[]`, agency#4633): its entry there gives the node's funding
    /// threshold and narrows who may read its funding. Every other org's entry for this node is ignored. Left out, the
    /// node takes no entry and runs with this file alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home_org: Option<Id>,
}

/// Where a node keeps the org root keys it holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RootKeyStore {
    /// Files outside the data directory, readable by the owner's OS user only.
    #[default]
    Files,
    /// The macOS login keychain, with Touch ID or the login password before each root signature.
    Keychain,
}

impl RootKeyStore {
    fn is_default(&self) -> bool {
        *self == Self::Files
    }
}

/// One of the owner's other home nodes, as configured: a label and its node origin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HomeNodeConfig {
    pub label: String,
    pub url: String,
}

impl HomeNodeConfig {
    pub fn new(label: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            url: url.into(),
        }
    }
}

fn default_true() -> bool {
    true
}

fn is_true(value: &bool) -> bool {
    *value
}

impl NodeConfig {
    /// A node's configuration with no hosted teams, trusted orgs, funding sources, Access, push, Web Push,
    /// or other home nodes.
    pub fn new(
        url: impl Into<String>,
        listen: impl Into<String>,
        account: Account,
        scrum: impl Into<PathBuf>,
    ) -> Self {
        Self {
            url: url.into(),
            listen: listen.into(),
            account,
            scrum: scrum.into(),
            runtime: None,
            runtimes: std::collections::BTreeMap::new(),
            teams: vec![],
            trusted: vec![],
            funding: vec![],
            access: None,
            oidc: None,
            push: None,
            web_push: None,
            hide_titles: false,
            home_nodes: vec![],
            logging: LoggingConfig::default(),
            audit: AuditConfig::default(),
            metrics: MetricsConfig::default(),
            outcomes: OutcomesConfig::default(),
            progress: ProgressConfig::default(),
            root_keys: RootKeyStore::Files,
            federation: FederationConfig::default(),
            local_clients: true,
            oldest_app: crate::app_floor::AppFloor::default(),
            plugins: vec![],
            root_approvals: vec![],
            home_org: None,
        }
    }

    /// The same configuration, described by its entry in `home_org`'s definition (`None`: by no org's).
    pub fn with_home_org(self, home_org: Option<Id>) -> Self {
        Self { home_org, ..self }
    }

    /// The same configuration with Cloudflare Access in front of the Client API.
    pub fn with_access(self, access: AccessConfig) -> Self {
        Self {
            access: Some(access),
            ..self
        }
    }

    /// The same configuration with `oidc` in front of the Client API.
    pub fn with_oidc(self, oidc: OidcConfig) -> Self {
        Self {
            oidc: Some(oidc),
            ..self
        }
    }

    /// Whether a sign-in provider (`access` or `oidc`) is set, well formed or not: with one, a direct local
    /// request may read but never write, and a malformed one must not make loopback the owner again.
    pub fn has_sign_in(&self) -> bool {
        self.access.is_some() || self.oidc.is_some()
    }

    /// The host name requests from outside name, from whichever sign-in provider is set.
    pub fn public_host(&self) -> Option<&str> {
        self.access
            .as_ref()
            .map(|access| access.public_host.as_str())
            .or_else(|| self.oidc.as_ref().map(|oidc| oidc.public_host.as_str()))
    }

    /// Whether the Client API admits direct local requests (`localClients`).
    pub fn with_local_clients(self, local_clients: bool) -> Self {
        Self {
            local_clients,
            ..self
        }
    }

    /// How the node takes the signed reads of other nodes (`federation`).
    pub fn with_federation(self, federation: FederationConfig) -> Self {
        Self { federation, ..self }
    }

    /// The owner's other home nodes (`homeNodes`).
    pub fn with_home_nodes(self, home_nodes: Vec<HomeNodeConfig>) -> Self {
        Self { home_nodes, ..self }
    }

    /// The same configuration, running every team that has no entry of its own with `runtime`.
    pub fn with_runtime(self, runtime: RuntimeCommand) -> Self {
        Self {
            runtime: Some(runtime),
            ..self
        }
    }

    /// The available plugins, as `config.json` lists them.
    pub fn plugins(&self) -> &[PluginConfig] {
        &self.plugins
    }

    pub fn with_plugins(self, plugins: Vec<PluginConfig>) -> Self {
        Self { plugins, ..self }
    }

    /// The available plugin `id`, when `config.json` has it.
    pub fn plugin(&self, id: &Id) -> Option<&PluginConfig> {
        self.plugins.iter().find(|plugin| &plugin.id == id)
    }

    pub fn hosted(&self, org: &Id, team: &Id) -> Option<&HostedTeam> {
        self.teams
            .iter()
            .find(|one| &one.org == org && &one.team == team)
    }

    /// Whether this node records a root for `org`.
    pub fn is_trusted(&self, org: &Id) -> bool {
        self.trusted.iter().any(|one| &one.org == org)
    }

    pub fn trusted_fingerprint(&self, org: &Id) -> Option<&str> {
        self.trusted
            .iter()
            .find(|one| &one.org == org)
            .map(|one| one.root_fingerprint.as_str())
    }

    /// Trusts `root_fingerprint` as the root of `org`. An org id names one org on a node, so this never
    /// replaces the fingerprint of another root; callers refuse that case first (see
    /// `invites::join` and `orgs::create`).
    pub fn trust(&mut self, org: Id, root_fingerprint: String) {
        if self.trusted.iter().any(|one| one.org == org) {
            return;
        }
        self.trusted.push(TrustedOrg {
            org,
            root_fingerprint,
            root_node: None,
        });
    }

    /// Moves the trust in `org` from one root key to the next, once a version that names the new root
    /// (signed by the old one) was accepted. Only the trusted fingerprint `from` is replaced.
    pub fn retrust(&mut self, org: &Id, from: &str, to: String) {
        self.retrust_at(org, from, to, None);
    }

    /// `retrust`, and where the new root's node is, when a verified finish named one: `None` for this node itself (it
    /// is the root's node, which records none) and for a version that moves the key and not the node. The old node is
    /// kept until a finish names another, since a rotation moves the key on the same node.
    pub fn retrust_at(&mut self, org: &Id, from: &str, to: String, root_node: Option<&str>) {
        let trusted = self
            .trusted
            .iter_mut()
            .find(|one| &one.org == org && one.root_fingerprint == from);
        if let Some(one) = trusted {
            one.root_fingerprint = to;
            if let Some(node) = root_node {
                one.root_node = (node != self.url).then(|| node.to_owned());
            }
        }
    }

    /// `trust`, and where the root's node is. It records the root's node only for the same root.
    pub fn trust_with_root_node(&mut self, org: Id, root_fingerprint: String, root_node: String) {
        self.trust(org.clone(), root_fingerprint.clone());
        let same = self
            .trusted
            .iter_mut()
            .find(|one| one.org == org && one.root_fingerprint == root_fingerprint);
        if let Some(one) = same {
            one.root_node = Some(root_node);
        }
    }

    /// Drops what this node trusts for `org`: the root's fingerprint and where the root's node is. Only for an org this
    /// node holds no copy of and waits for no join of.
    pub fn untrust(&mut self, org: &Id) {
        self.trusted.retain(|one| &one.org != org);
    }

    pub fn root_node(&self, org: &Id) -> Option<&str> {
        self.trusted
            .iter()
            .find(|one| &one.org == org)
            .and_then(|one| one.root_node.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(raw: &str) -> Id {
        Id::parse(raw).unwrap()
    }

    #[test]
    fn trusting_never_replaces_another_roots_fingerprint() {
        let account = Account {
            id: id("alice"),
            label: "Alice".into(),
        };
        let mut config =
            NodeConfig::new("http://127.0.0.1:4400", "127.0.0.1:4400", account, "scrum");
        let acme = id("acme");
        config.trust_with_root_node(acme.clone(), "a".repeat(32), "https://a.example".into());
        config.trust(acme.clone(), "b".repeat(32));
        config.trust_with_root_node(acme.clone(), "b".repeat(32), "https://b.example".into());
        assert_eq!(
            config.trusted_fingerprint(&acme),
            Some("a".repeat(32).as_str())
        );
        assert_eq!(config.root_node(&acme), Some("https://a.example"));
        config.trust_with_root_node(acme.clone(), "a".repeat(32), "https://moved.example".into());
        assert_eq!(
            config.root_node(&acme),
            Some("https://moved.example"),
            "the same root may move"
        );
        assert_eq!(config.trusted.len(), 1);
    }
}
