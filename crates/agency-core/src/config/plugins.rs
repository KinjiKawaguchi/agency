//! `plugins` of `config.json` ("Plugins" in docs/protocol.md): what this node can run. Only the machine adds to it: no
//! route of the Client API gives the node a command, an argument, an environment, a path or a key, and a request names a
//! plugin by its id alone. The node checks every entry when it starts and refuses one it cannot take, naming it.
use crate::plugins::built_in::{is_reserved, BuiltIns, BUILT_IN_PREFIX};
use agency_proto::org::printable;
use agency_proto::plugin::SettingValue;
use agency_proto::Id;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// At most this many plugins are available.
pub const MAX_PLUGINS: usize = 20;
/// How long a call may take: 20 seconds when left out, at most 60.
pub const DEFAULT_TIMEOUT_SECONDS: u32 = 20;
pub const MAX_TIMEOUT_SECONDS: u32 = 60;
const MAX_LABEL: usize = 80;
const MAX_READS: usize = 200;
const MAX_ENV: usize = 64;

/// A key a plugin uses: the words the owner sees, and the environment variable of the node's process that holds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct PluginKeyConfig {
    pub name: String,
    pub env: String,
}

impl PluginKeyConfig {
    pub fn new(name: impl Into<String>, env: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            env: env.into(),
        }
    }
}

/// An entry of `plugins`: a command the owner wrote (`command` is its argv, run with no shell), or a plugin built into
/// the node, written `{ id, settings }`. `settings` are those of a plugin with keys, here and nowhere else.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct PluginConfig {
    pub id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reads: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<PluginKeyConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<BTreeMap<String, SettingValue>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_seconds: Option<u32>,
}

impl PluginConfig {
    /// A command the owner wrote: its id, its name, one line on what it reads, and its argv.
    pub fn command(
        id: Id,
        label: impl Into<String>,
        reads: impl Into<String>,
        argv: Vec<String>,
    ) -> Self {
        Self {
            id,
            label: Some(label.into()),
            reads: Some(reads.into()),
            command: Some(argv),
            keys: vec![],
            settings: None,
            timeout_seconds: None,
        }
    }

    /// The entry of a plugin built into the node: its id, and its keys and settings through `with_keys` and
    /// `with_settings`. It has none of the words a command has, which are the node's own.
    pub fn built_in(id: Id) -> Self {
        Self {
            id,
            label: None,
            reads: None,
            command: None,
            keys: vec![],
            settings: None,
            timeout_seconds: None,
        }
    }

    pub fn with_keys(self, keys: Vec<PluginKeyConfig>) -> Self {
        Self { keys, ..self }
    }

    pub fn with_settings(self, settings: BTreeMap<String, SettingValue>) -> Self {
        Self {
            settings: Some(settings),
            ..self
        }
    }

    pub fn with_timeout_seconds(self, seconds: u32) -> Self {
        Self {
            timeout_seconds: Some(seconds),
            ..self
        }
    }

    /// Whether the plugin uses keys, which decides that its settings are in this entry only.
    pub fn has_keys(&self) -> bool {
        !self.keys.is_empty()
    }

    /// The seconds a call may take.
    pub fn timeout(&self) -> u32 {
        self.timeout_seconds.unwrap_or(DEFAULT_TIMEOUT_SECONDS)
    }

    /// Whether the entry is of a plugin built into the node: it has no command.
    pub fn is_built_in(&self) -> bool {
        self.command.is_none()
    }

    /// The entry of a plugin built into the node, checked at `at` (`plugins[n]`): an id the node has a plugin for,
    /// none of the words a command has, as many keys as the plugin uses, and settings it takes.
    fn check_built_in(&self, at: &str, built_ins: &BuiltIns) -> Result<(), String> {
        if !is_reserved(&self.id) {
            return Err(format!(
                "{at} has no command, and its id does not begin {BUILT_IN_PREFIX}, which is how a plugin built into the node is named"
            ));
        }
        let Some(plugin) = built_ins.find(&self.id) else {
            return Err(format!(
                "{at}.id {} names no plugin built into this node",
                self.id
            ));
        };
        for (member, is_there) in [
            ("label", self.label.is_some()),
            ("reads", self.reads.is_some()),
            ("timeoutSeconds", self.timeout_seconds.is_some()),
        ] {
            if is_there {
                return Err(format!(
                    "{at}.{member}: a plugin built into the node has its own words and bounds, which an entry does not set"
                ));
            }
        }
        if self.keys.len() != plugin.key_count() {
            return Err(format!(
                "{at}.keys: this plugin uses {} keys, not {}",
                plugin.key_count(),
                self.keys.len()
            ));
        }
        self.check_keys(at)?;
        self.check_settings_place(at)?;
        match &self.settings {
            Some(settings) => plugin
                .check_settings(settings)
                .map_err(|why| format!("{at}.settings{why}")),
            None => Ok(()),
        }
    }

    fn check_keys(&self, at: &str) -> Result<(), String> {
        for (index, key) in self.keys.iter().enumerate() {
            text(
                &format!("{at}.keys[{index}].name"),
                Some(&key.name),
                MAX_LABEL,
            )?;
            if !is_env_name(&key.env) {
                return Err(format!(
                    "{at}.keys[{index}].env is not a variable name ([A-Z][A-Z0-9_]{{0,63}})"
                ));
            }
        }
        Ok(())
    }

    fn check_settings_place(&self, at: &str) -> Result<(), String> {
        if self.settings.is_some() && !self.has_keys() {
            return Err(format!(
                "{at}.settings: only a plugin with keys has its settings here; one without keys takes them where it is attached"
            ));
        }
        Ok(())
    }

    /// The entry checked at `at` (`plugins[n]`), saying what is wrong where.
    fn check(&self, at: &str, built_ins: &BuiltIns) -> Result<(), String> {
        let Some(argv) = &self.command else {
            return self.check_built_in(at, built_ins);
        };
        if is_reserved(&self.id) {
            return Err(format!(
                "{at}.id {} begins {BUILT_IN_PREFIX}, which is the node's: a command's id may not; rename it here",
                self.id
            ));
        }
        if argv.is_empty() || argv.iter().any(String::is_empty) {
            return Err(format!("{at}.command is not an argv of words"));
        }
        text(&format!("{at}.label"), self.label.as_deref(), MAX_LABEL)?;
        text(&format!("{at}.reads"), self.reads.as_deref(), MAX_READS)?;
        self.check_keys(at)?;
        self.check_settings_place(at)?;
        if self
            .timeout_seconds
            .is_some_and(|seconds| seconds == 0 || seconds > MAX_TIMEOUT_SECONDS)
        {
            return Err(format!(
                "{at}.timeoutSeconds is not 1 to {MAX_TIMEOUT_SECONDS}"
            ));
        }
        Ok(())
    }
}

/// A label of 1 to `limit` characters, on one line, with no hidden character.
fn text(at: &str, value: Option<&str>, limit: usize) -> Result<(), String> {
    let Some(value) = value else {
        return Err(format!("{at} is missing"));
    };
    let count = value.chars().count();
    if count == 0 || count > limit || printable(value) != value {
        return Err(format!("{at} is not 1 to {limit} characters on one line"));
    }
    Ok(())
}

/// `[A-Z][A-Z0-9_]{0,63}`.
fn is_env_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|first| first.is_ascii_uppercase())
        && name.len() <= MAX_ENV
        && chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// Every entry of `plugins`, as the node checks them when it starts: at most 20, each id once, each entry whole.
pub fn check_plugins(plugins: &[PluginConfig], built_ins: &BuiltIns) -> Result<(), String> {
    if plugins.len() > MAX_PLUGINS {
        return Err(format!("plugins has more than {MAX_PLUGINS} entries"));
    }
    let mut ids = HashSet::new();
    for (index, plugin) in plugins.iter().enumerate() {
        let at = format!("plugins[{index}]");
        if !ids.insert(&plugin.id) {
            return Err(format!("{at}.id {} is given twice", plugin.id));
        }
        plugin.check(&at, built_ins)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(raw: &str) -> Id {
        Id::parse(raw).unwrap()
    }

    fn deps() -> PluginConfig {
        PluginConfig::command(
            id("deps"),
            "Dependency alerts",
            "Open alerts",
            vec!["/bin/deps".into()],
        )
    }

    fn refusal(plugins: &[PluginConfig]) -> String {
        check_plugins(plugins, &BuiltIns::default()).unwrap_err()
    }

    #[test]
    fn a_command_entry_is_taken_with_its_keys_settings_and_timeout() {
        let keyed = deps()
            .with_keys(vec![PluginKeyConfig::new("Token", "GH_TOKEN_1")])
            .with_settings(BTreeMap::from([(
                "repos".into(),
                SettingValue::Lines(vec!["acme/app".into()]),
            )]))
            .with_timeout_seconds(60);
        assert_eq!(accepted(std::slice::from_ref(&keyed)), Ok(()));
        assert_eq!(keyed.timeout(), 60);
        assert_eq!(deps().timeout(), 20);
        let twenty: Vec<PluginConfig> = (0..20)
            .map(|n| PluginConfig {
                id: id(&format!("p{n}")),
                ..deps()
            })
            .collect();
        assert_eq!(accepted(&twenty), Ok(()));
    }

    #[test]
    fn an_entry_the_node_cannot_take_is_refused_naming_where() {
        let no_command = PluginConfig::built_in(id("agency-elsewhere"));
        let not_agencys = PluginConfig::built_in(id("deps"));
        let cases = [
            (
                vec![no_command],
                "plugins[0].id agency-elsewhere names no plugin built into this node",
            ),
            (
                vec![not_agencys],
                "plugins[0] has no command, and its id does not begin agency-",
            ),
            (
                vec![PluginConfig {
                    id: id("agency-deps"),
                    ..deps()
                }],
                "plugins[0].id agency-deps begins agency-",
            ),
            (
                vec![PluginConfig {
                    command: Some(vec![]),
                    ..deps()
                }],
                "plugins[0].command",
            ),
            (
                vec![PluginConfig {
                    command: Some(vec!["".into()]),
                    ..deps()
                }],
                "plugins[0].command",
            ),
            (
                vec![PluginConfig {
                    label: None,
                    ..deps()
                }],
                "plugins[0].label is missing",
            ),
            (
                vec![PluginConfig {
                    label: Some("l".repeat(81)),
                    ..deps()
                }],
                "plugins[0].label",
            ),
            (
                vec![PluginConfig {
                    label: Some("two\nlines".into()),
                    ..deps()
                }],
                "plugins[0].label",
            ),
            (
                vec![PluginConfig {
                    reads: Some("r".repeat(201)),
                    ..deps()
                }],
                "plugins[0].reads",
            ),
            (
                vec![PluginConfig {
                    reads: Some(String::new()),
                    ..deps()
                }],
                "plugins[0].reads",
            ),
            (
                vec![deps().with_keys(vec![PluginKeyConfig::new("", "TOKEN")])],
                "plugins[0].keys[0].name",
            ),
            (
                vec![deps().with_keys(vec![PluginKeyConfig::new("T", "lower")])],
                "plugins[0].keys[0].env",
            ),
            (
                vec![deps().with_keys(vec![PluginKeyConfig::new("T", "1TOKEN")])],
                "plugins[0].keys[0].env",
            ),
            (
                vec![deps().with_keys(vec![PluginKeyConfig::new("T", "A".repeat(65))])],
                "plugins[0].keys[0].env",
            ),
            (
                vec![deps().with_settings(BTreeMap::new())],
                "plugins[0].settings",
            ),
            (
                vec![deps().with_timeout_seconds(0)],
                "plugins[0].timeoutSeconds",
            ),
            (
                vec![deps().with_timeout_seconds(61)],
                "plugins[0].timeoutSeconds",
            ),
            (vec![deps(), deps()], "plugins[1].id deps is given twice"),
            (
                (0..21)
                    .map(|n| PluginConfig {
                        id: id(&format!("p{n}")),
                        ..deps()
                    })
                    .collect(),
                "more than 20",
            ),
        ];
        for (plugins, words) in cases {
            let refused = refusal(&plugins);
            assert!(refused.contains(words), "{words}: {refused}");
        }
        let longest = deps().with_keys(vec![PluginKeyConfig::new("l".repeat(80), "A".repeat(64))]);
        assert_eq!(
            accepted(&[PluginConfig {
                reads: Some("r".repeat(200)),
                ..longest
            }]),
            Ok(())
        );
    }

    fn accepted(plugins: &[PluginConfig]) -> Result<(), String> {
        check_plugins(plugins, &BuiltIns::default())
    }

    struct Fake {
        keys: usize,
    }

    #[async_trait::async_trait]
    impl crate::ports::BuiltInPlugin for Fake {
        fn id(&self) -> Id {
            id("agency-fake")
        }
        fn label(&self) -> &str {
            "Fake"
        }
        fn reads(&self) -> &str {
            "Nothing"
        }
        fn key_count(&self) -> usize {
            self.keys
        }
        fn describe(&self) -> agency_proto::plugin::Description {
            unreachable!("not described by the entry check")
        }
        fn check_settings(&self, settings: &BTreeMap<String, SettingValue>) -> Result<(), String> {
            match settings.get("repos") {
                Some(SettingValue::Lines(lines))
                    if lines.iter().any(|line| !line.contains('/')) =>
                {
                    Err(".repos is not owner/name".into())
                }
                _ => Ok(()),
            }
        }
        async fn read(
            &self,
            _: &agency_proto::plugin::ReadRequest,
            _: &[crate::ports::BuiltInKey],
        ) -> Result<Vec<u8>, crate::ports::PluginFailure> {
            unreachable!("not read by the entry check")
        }
    }

    fn built_ins(keys: usize) -> BuiltIns {
        BuiltIns::new(vec![std::sync::Arc::new(Fake { keys })])
    }

    fn entry() -> PluginConfig {
        PluginConfig::built_in(id("agency-fake"))
    }

    #[test]
    fn an_entry_of_a_plugin_built_in_is_required_and_is_taken_with_its_keys_and_settings() {
        assert_eq!(check_plugins(&[entry()], &built_ins(0)), Ok(()));
        let keyed = entry()
            .with_keys(vec![PluginKeyConfig::new("Token", "FAKE_TOKEN")])
            .with_settings(BTreeMap::from([(
                "repos".into(),
                SettingValue::Lines(vec!["acme/app".into()]),
            )]));
        assert_eq!(
            check_plugins(std::slice::from_ref(&keyed), &built_ins(1)),
            Ok(())
        );
        assert!(keyed.is_built_in() && !deps().is_built_in());
    }

    #[test]
    fn an_entry_of_a_plugin_built_in_that_the_node_cannot_take_is_refused_naming_where() {
        let keyed = |entry: PluginConfig| {
            entry.with_keys(vec![PluginKeyConfig::new("Token", "FAKE_TOKEN")])
        };
        let cases = [
            (
                vec![entry()],
                built_ins(1),
                "plugins[0].keys: this plugin uses 1 keys, not 0",
            ),
            (
                vec![keyed(entry())],
                built_ins(0),
                "plugins[0].keys: this plugin uses 0 keys, not 1",
            ),
            (
                vec![PluginConfig {
                    label: Some("Mine".into()),
                    ..entry()
                }],
                built_ins(0),
                "plugins[0].label: a plugin built into the node has its own words",
            ),
            (
                vec![PluginConfig {
                    reads: Some("x".into()),
                    ..entry()
                }],
                built_ins(0),
                "plugins[0].reads",
            ),
            (
                vec![entry().with_timeout_seconds(5)],
                built_ins(0),
                "plugins[0].timeoutSeconds",
            ),
            (
                vec![entry().with_settings(BTreeMap::new())],
                built_ins(0),
                "plugins[0].settings: only a plugin with keys",
            ),
            (
                vec![keyed(entry()).with_settings(BTreeMap::from([(
                    "repos".into(),
                    SettingValue::Lines(vec!["acme".into()]),
                )]))],
                built_ins(1),
                "plugins[0].settings.repos is not owner/name",
            ),
            (
                vec![keyed(entry()).with_keys(vec![PluginKeyConfig::new("T", "lower")])],
                built_ins(1),
                "plugins[0].keys[0].env",
            ),
            (
                vec![entry()],
                BuiltIns::default(),
                "names no plugin built into this node",
            ),
        ];
        for (plugins, known, words) in cases {
            let refused = check_plugins(&plugins, &known).unwrap_err();
            assert!(refused.contains(words), "{words}: {refused}");
        }
    }
}
