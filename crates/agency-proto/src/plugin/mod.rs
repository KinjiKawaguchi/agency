//! Unit plugins (docs/protocol.md, "Plugins"): what the owner's node runs to watch a unit that has no KPI, the
//! `agency-plugin/1` exchange with a plugin's command, its rules, and the answers of the Client API's plugin routes.
//! What a plugin reads is business data: it stays on the owner's node and is read only by the owner.
mod answer;
mod numbers;
mod routes;
mod rules;
mod settings;

pub use answer::{
    read_answer, read_command_answer, read_describe, BadAnswer, MAX_ANSWER_BYTES, MIN_KEY_CHARS,
};
pub use numbers::{OutputSpec, PluginNumber, MAX_NUMBERS, MAX_OUTPUTS};
pub use routes::*;
pub use rules::{beyond, evaluate, Beyond, RuleState, MAX_BEYOND_SHOWN};
pub use settings::{check_setting, MAX_CHOICES, MAX_INTEGER, MAX_LINES, MAX_TEXT, MAX_URL};

use crate::explanation::Part;
use crate::ids::Id;
use crate::target::TargetValue;
use crate::timestamp::{Date, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

/// The exchange a plugin's command speaks, which its `describe` must list.
pub const PROTOCOL: &str = "agency-plugin/1";
/// At most this many settings and rules a plugin declares.
pub const MAX_SETTINGS: usize = 10;
pub const MAX_RULES: usize = 20;
/// At most this many measures in one answer: one for each rule, and as many again.
pub const MAX_MEASURES: usize = 2 * MAX_RULES;
/// The most characters of a plugin's `version`, and of a setting's or a rule's `label`.
pub const MAX_VERSION: usize = 64;
pub const MAX_LABEL: usize = 80;

/// What kind of value a setting takes, and how the node checks it before it keeps or sends one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SettingKind {
    /// At most 200 characters on one line.
    Text,
    /// A whole number of at most 9 digits.
    Integer,
    /// At most 50 lines, each a `text`.
    Lines,
    /// An `https` address with a host, no user information, at most 2,048 characters.
    Url,
    /// One of the spec's `choices`.
    Choice,
}

/// A setting's value: a text (`text`, `url`, `choice`), a whole number (`integer`), or lines (`lines`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(untagged)]
#[ts(export)]
pub enum SettingValue {
    /// At most 9 digits, so a JSON number that a client reads exactly.
    Integer(#[ts(type = "number")] i64),
    Text(String),
    Lines(Vec<String>),
}

/// A setting a plugin takes, as its `describe` declares it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct SettingSpec {
    pub name: Id,
    pub label: String,
    pub kind: SettingKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<SettingValue>,
}

/// Whether a rule holds when its measure is at most its limit, or at least.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RuleKind {
    AtMost,
    AtLeast,
}

/// The unit a rule's measure and limit are in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RuleUnit {
    Count,
    Percent,
    Seconds,
    Ratio,
}

/// A rule a plugin offers: a limit on one of its measures, which the owner sets when attaching.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct RuleSpec {
    pub id: Id,
    pub label: String,
    pub kind: RuleKind,
    pub measure: Id,
    pub unit: RuleUnit,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<TargetValue>,
}

/// The answer to `describe`: the exchanges the command speaks, its version, and what it takes and offers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct Description {
    pub plugins: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub settings: Vec<SettingSpec>,
    pub rules: Vec<RuleSpec>,
    /// The numbers it can give day by day, at most `MAX_OUTPUTS`: left out when it gives none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<OutputSpec>>", optional)]
    pub outputs: Vec<OutputSpec>,
}

/// What the node writes to a command's stdin to learn what it takes and offers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DescribeRequest {
    pub plugin: String,
    pub op: String,
}

impl DescribeRequest {
    pub fn new() -> Self {
        Self {
            plugin: PROTOCOL.to_owned(),
            op: "describe".to_owned(),
        }
    }
}

impl Default for DescribeRequest {
    fn default() -> Self {
        Self::new()
    }
}

/// What the node writes to a command's stdin for a read: the org and the unit, the attachment's settings, and the
/// node's time. Nothing of it goes into the command's argv or environment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadRequest {
    pub plugin: String,
    pub op: String,
    pub org: Id,
    pub unit: Id,
    pub settings: BTreeMap<String, SettingValue>,
    pub now: Timestamp,
    /// The node's calendar day at `now`, in its time zone: what a plugin dates its numbers by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub today: Option<Date>,
}

impl ReadRequest {
    pub fn new(
        org: Id,
        unit: Id,
        settings: BTreeMap<String, SettingValue>,
        now: Timestamp,
    ) -> Self {
        Self {
            plugin: PROTOCOL.to_owned(),
            op: "read".to_owned(),
            org,
            unit,
            settings,
            now,
            today: None,
        }
    }

    pub fn with_today(self, today: Date) -> Self {
        Self {
            today: Some(today),
            ..self
        }
    }
}

/// At most this many items under one measure.
pub const MAX_MEASURE_ITEMS: usize = 50;
/// The longest name of an item, in characters.
pub const MAX_ITEM_NAME: usize = 80;

/// What one item (a repository, a service) contributes to a measure, in the measure's unit: the value of the item's
/// own, which the node compares with a rule's limit as it does the measure's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MeasureItem {
    /// As the plugin's parts name the item, so that a client can set the two side by side.
    pub name: String,
    pub value: TargetValue,
}

impl MeasureItem {
    pub fn new(name: impl Into<String>, value: TargetValue) -> Self {
        Self {
            name: name.into(),
            value,
        }
    }
}

/// One figure of a read, by the id a rule names as its `measure`, and optionally the figures of the items it is made of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
#[non_exhaustive]
pub struct Measure {
    pub id: Id,
    pub value: TargetValue,
    /// The items the measure is made of, at most `MAX_MEASURE_ITEMS`, each name once, in the order the plugin gives
    /// them: left out when the plugin gives none. The node names those that break a rule (`Beyond`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<MeasureItem>,
}

impl Measure {
    pub fn new(id: Id, value: TargetValue) -> Self {
        Self {
            id,
            value,
            items: vec![],
        }
    }

    pub fn with_items(self, items: Vec<MeasureItem>) -> Self {
        Self { items, ..self }
    }
}

/// A read as the node keeps it: the parts of the panel (the explanation's catalog without `mock`, made printable)
/// and the measures the rules are evaluated on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReadAnswer {
    pub parts: Vec<Part>,
    /// The parts of a plugin built into the node in another language, each rendering from the same read as `parts`
    /// (English) and the measures. A command's answer has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translations: Option<Translations>,
    pub measures: Vec<Measure>,
    /// The numbers of its outputs, at most `MAX_NUMBERS`, one for each output and day.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<PluginNumber>>", optional)]
    pub numbers: Vec<PluginNumber>,
    /// The outputs this read could not give, at most `MAX_OUTPUTS`: a KPI that takes one says it cannot be read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Id>>", optional)]
    pub unread: Vec<Id>,
    /// The outputs that have nothing to count in this unit, at most `MAX_OUTPUTS`: a KPI that takes one says so.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Id>>", optional)]
    pub nothing_to_count: Vec<Id>,
    /// The outputs another node counts, at most `MAX_OUTPUTS`: a KPI that takes one says so.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Id>>", optional)]
    pub counted_elsewhere: Vec<Id>,
    /// The outputs with nothing to count because the unit has no team, or its team no repository, at most
    /// `MAX_OUTPUTS`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Id>>", optional)]
    pub no_team_or_repository: Vec<Id>,
    /// The outputs that cannot be told apart because the unit's team shares its repositories, at most `MAX_OUTPUTS`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Id>>", optional)]
    pub shared_repository: Vec<Id>,
}

/// The renderings of a built-in plugin's parts other than English: `ja` is the one language of this version, and a
/// key of another name is not an answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Translations {
    pub ja: Vec<Part>,
}

/// The language a client reads in: English, or the one language the node has renderings of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    Japanese,
}

impl Language {
    /// The language the query parameter `lang` names: `ja` is Japanese, and any other word or none is English.
    pub fn from_query(word: Option<&str>) -> Self {
        match word {
            Some("ja") => Self::Japanese,
            _ => Self::English,
        }
    }
}

impl ReadAnswer {
    /// The parts to show a reader of `language`: its rendering when the answer has one, else the English parts.
    pub fn parts_for(&self, language: Language) -> &[Part] {
        match (language, &self.translations) {
            (Language::Japanese, Some(translations)) => &translations.ja,
            _ => &self.parts,
        }
    }
}

impl ReadAnswer {
    /// The value of the measure `id`, when the read gave one.
    pub fn measure(&self, id: &Id) -> Option<&TargetValue> {
        self.measures
            .iter()
            .find(|measure| &measure.id == id)
            .map(|measure| &measure.value)
    }
}
