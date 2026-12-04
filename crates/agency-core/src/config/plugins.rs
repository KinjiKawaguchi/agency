//! `plugins` of `config.json` ("Plugins" in docs/protocol.md): what this node can run. Only the machine adds to it: no
//! route of the Client API gives the node a command, an argument, an environment, a path or a key, and a request names a
//! plugin by its id alone. The node checks every entry when it starts and refuses one it cannot take, naming it.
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

    /// The entry checked at `at` (`plugins[n]`), saying what is wrong where.
    fn check(&self, at: &str) -> Result<(), String> {
        let Some(argv) = &self.command else {
            // No plugin is built into this node yet, so an entry without a command names none.
            return Err(format!(
                "{at} has no command and names no plugin built into this node"
            ));
        };
        if argv.is_empty() || argv.iter().any(String::is_empty) {
            return Err(format!("{at}.command is not an argv of words"));
        }
        text(&format!("{at}.label"), self.label.as_deref(), MAX_LABEL)?;
        text(&format!("{at}.reads"), self.reads.as_deref(), MAX_READS)?;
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
        if self.settings.is_some() && !self.has_keys() {
            return Err(format!(
                "{at}.settings: only a plugin with keys has its settings here; one without keys takes them where it is attached"
            ));
        }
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
pub fn check_plugins(plugins: &[PluginConfig]) -> Result<(), String> {
    if plugins.len() > MAX_PLUGINS {
        return Err(format!("plugins has more than {MAX_PLUGINS} entries"));
    }
    let mut ids = HashSet::new();
    for (index, plugin) in plugins.iter().enumerate() {
        let at = format!("plugins[{index}]");
        if !ids.insert(&plugin.id) {
            return Err(format!("{at}.id {} is given twice", plugin.id));
        }
        plugin.check(&at)?;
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
        check_plugins(plugins).unwrap_err()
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
        assert_eq!(check_plugins(std::slice::from_ref(&keyed)), Ok(()));
        assert_eq!(keyed.timeout(), 60);
        assert_eq!(deps().timeout(), 20);
        let twenty: Vec<PluginConfig> = (0..20)
            .map(|n| PluginConfig {
                id: id(&format!("p{n}")),
                ..deps()
            })
            .collect();
        assert_eq!(check_plugins(&twenty), Ok(()));
    }

    #[test]
    fn an_entry_the_node_cannot_take_is_refused_naming_where() {
        let built_in = PluginConfig {
            command: None,
            label: None,
            reads: None,
            ..deps()
        };
        let cases = [
            (vec![built_in], "plugins[0] has no command"),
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
            check_plugins(&[PluginConfig {
                reads: Some("r".repeat(200)),
                ..longest
            }]),
            Ok(())
        );
    }
}
