//! The answers and the body of the Client API's plugin routes ("The routes" under "Plugins"). Every one is the owner's.
use super::{
    Beyond, OutputSpec, RuleKind, RuleSpec, RuleState, RuleUnit, SettingSpec, SettingValue,
};
use crate::explanation::Part;
use crate::ids::Id;
use crate::target::TargetValue;
use crate::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

/// Whether a plugin is built into the node or is a command the owner wrote into `config.json`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Provider {
    Node,
    Command,
}

/// A key a plugin uses, by the words the owner sees, and whether its variable is set and long enough. It has no member
/// that could hold a value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PluginKey {
    pub name: String,
    pub is_set: bool,
}

/// A unit of an org of the node's account.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UnitOf {
    pub org: Id,
    pub unit: Id,
}

/// An available plugin. `keys` is left out when the node could not tell, which means the keys cannot be read, never that
/// the plugin has none. `version`, `settings`, `rules` and `outputs` are its last `describe`'s; `label` and `reads` its
/// entry's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct PluginEntry {
    pub id: Id,
    pub label: String,
    pub reads: String,
    pub provider: Provider,
    pub is_on: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keys: Option<Vec<PluginKey>>,
    pub settings: Vec<SettingSpec>,
    pub rules: Vec<RuleSpec>,
    /// The numbers it can give a KPI day by day.
    pub outputs: Vec<OutputSpec>,
    /// At most 100, in every org of the account, on or off.
    pub attached_to: Vec<UnitOf>,
}

/// `GET /api/plugins`: the node's own plugins, then those of `config.json` in its order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PluginList {
    pub plugins: Vec<PluginEntry>,
}

/// What a broken rule does: `mark` marks its unit in the org tree, `notify` tells the owner and `request` files a
/// request of the node's own (see "When a rule breaks"). A node takes `notify` and `request` only when it lists
/// `ruleActions`; one that does not refuses them (400).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OnBroken {
    Mark,
    Notify,
    Request,
}

/// The owner's limit of a rule, in the rule's unit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct RuleLimit {
    pub rule: Id,
    pub limit: TargetValue,
}

/// The body of `PUT /api/orgs/<org>/units/<unit>/plugins/<plugin>`. An unknown member is refused (400), and so is
/// `settings` for a plugin that has keys (its settings are in `config.json` only).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct PluginAttachInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<BTreeMap<String, SettingValue>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits: Option<Vec<RuleLimit>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_broken: Option<Vec<OnBroken>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every_seconds: Option<u32>,
}

/// A plugin attached to a unit, as the node keeps it and `PUT` answers it: the settings (none for a plugin with keys),
/// the owner's limits, what a broken rule does (`[]` when left out), and how often it is read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PluginAttachment {
    pub org: Id,
    pub unit: Id,
    pub plugin: Id,
    pub settings: BTreeMap<String, SettingValue>,
    pub limits: Vec<RuleLimit>,
    pub on_broken: Vec<OnBroken>,
    pub every_seconds: u32,
}

/// The body of `PUT /api/orgs/<org>/kpis/<kpi>/source`: the output of the plugin attached to `unit` that the KPI takes
/// its numbers from. An unknown member is refused (400).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct KpiSourceInput {
    pub unit: Id,
    pub plugin: Id,
    pub output: Id,
}

/// A KPI that takes its numbers from an output of an attached plugin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KpiSource {
    pub kpi: Id,
    pub unit: Id,
    pub plugin: Id,
    pub output: Id,
}

/// `GET /api/orgs/<org>/kpi-sources`, sorted by KPI: those of the KPIs and units the definition names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KpiSourceList {
    pub sources: Vec<KpiSource>,
}

/// How often an attachment is read: 300 to 86,400 seconds, 3,600 when left out.
pub const MIN_EVERY_SECONDS: u32 = 300;
pub const MAX_EVERY_SECONDS: u32 = 86_400;
pub const DEFAULT_EVERY_SECONDS: u32 = 3_600;
/// At most this many attachments in an org.
pub const MAX_ATTACHMENTS: usize = 100;

/// Where a panel stands: before the first read has ended, a current answer, a last good answer older than three times
/// `everySeconds`, or no answer to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PanelState {
    Waiting,
    Ok,
    Stale,
    Unreadable,
}

/// Why a panel is `unreadable`: words of the node's own, never a plugin's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum UnreadableReason {
    TimedOut,
    Failed,
    BadAnswer,
    KeyMissing,
    SettingsChanged,
}

/// An attachment of an org's plugin that is on, for the org tree: its panel's state, how many of its rules are broken
/// and unknown, and whether the tree marks its unit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct OrgAttachment {
    pub unit: Id,
    pub plugin: Id,
    pub state: PanelState,
    pub broken: u32,
    pub unknown: u32,
    /// Whether the org tree marks the unit: a rule is broken and the attachment's `onBroken` holds `mark`. The node
    /// decides it, so that a mark is always the owner's choice; a client marks nothing when it is left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marked: Option<bool>,
}

/// `GET /api/orgs/<org>/plugins`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OrgPlugins {
    pub org: Id,
    pub attachments: Vec<OrgAttachment>,
}

/// A rule on a panel. `measure` is the plugin's figure, left out for `unknown`; `limit` is the one in force.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct PanelRule {
    pub rule: Id,
    pub label: String,
    pub kind: RuleKind,
    pub unit: RuleUnit,
    pub state: RuleState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure: Option<TargetValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<TargetValue>,
    /// The items that break a broken rule, when the plugin gave the items of its measure: left out otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beyond: Option<Beyond>,
}

/// A plugin's panel on a unit: attached to it (`unit` is that unit) or to a unit above it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct Panel {
    pub plugin: Id,
    pub label: String,
    pub reads: String,
    pub unit: Id,
    pub every_seconds: u32,
    pub state: PanelState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<UnreadableReason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_at: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts: Option<Vec<Part>>,
    pub rules: Vec<PanelRule>,
    /// What a save of the attachment has to send back so as to drop nothing (as `PUT` takes them). Only on the panel of
    /// the unit's own attachment (`unit` is the unit asked for), never on one attached above it: what the owner set
    /// here, `[]` when nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_broken: Option<Vec<OnBroken>>,
    /// The owner's own limits, as stored (`rules[].limit` is the one in force, which may be a rule's default). Only on
    /// the unit's own panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits: Option<Vec<RuleLimit>>,
    /// The settings of an attachment of a plugin that has **no keys**. Left out for a plugin with keys (its settings
    /// are in `config.json` only) and on a panel attached above the unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<BTreeMap<String, SettingValue>>,
}

/// `GET /api/orgs/<org>/units/<unit>/plugins`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UnitPlugins {
    pub org: Id,
    pub unit: Id,
    pub panels: Vec<Panel>,
}
