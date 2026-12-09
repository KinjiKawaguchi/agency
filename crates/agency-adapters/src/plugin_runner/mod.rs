//! The commands of the plugins available on this node, run as `agency-plugin/1` says ("How a command is run" of
//! "Plugins" in docs/protocol.md): the argv of the entry with no shell; an environment of `PATH` and the entry's keys
//! and nothing else; a working directory of the plugin's own; one request on stdin; an answer of at most 256 KiB read
//! within the entry's `timeoutSeconds`; standard error dropped. A key that is unset or too short means no run.
mod built_in;
mod descriptors;
mod limits;
mod plugins;
mod process;
#[cfg(target_os = "linux")]
mod reaper;
mod slots;
mod workdir;

pub use built_in::{BuiltInRunner, SharedEnvironment, CALL_SECONDS};
pub use plugins::Plugins;

use crate::Log;
use agency_core::config::PluginConfig;
use agency_core::ports::{PluginFailure, PluginRunner};
use agency_proto::canonical::canonical_of;
use agency_proto::plugin::{
    read_command_answer, read_describe, BadAnswer, DescribeRequest, Description, ReadAnswer,
    ReadRequest, MIN_KEY_CHARS,
};
use async_trait::async_trait;
use process::{Call, Ended};
use slots::Slots;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The directory the plugins' working directories are made in, beside the switches (`plugins/state.json`).
const PLUGIN_DIRS: &str = "plugins";

/// Where the values of the node's environment variables come from: the node's process, or a test's.
pub type Environment = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// A value given to a command in its environment. It is never printed: `Debug` says only that it is hidden, and there
/// is no `Display`.
pub(crate) struct Secret(String);

impl Secret {
    fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Secret(hidden)")
    }
}

/// What a command is given: its environment, and the values of its keys alone, for the tripwire.
struct Given {
    env: Vec<(String, Secret)>,
    keys: Vec<String>,
}

pub struct CommandPlugins {
    dirs: PathBuf,
    environment: Environment,
    slots: Slots,
    log: Log,
}

impl CommandPlugins {
    /// The runner of the node whose data directory is `data`, giving keys from the node's own environment.
    pub fn new(data: &Path, log: Log) -> Self {
        Self {
            dirs: data.join(PLUGIN_DIRS),
            environment: Box::new(|name| std::env::var(name).ok()),
            slots: Slots::new(),
            log,
        }
    }

    /// The same, with the variables `environment` gives in place of the process's.
    pub fn with_environment(self, environment: Environment) -> Self {
        Self {
            environment,
            ..self
        }
    }

    /// `PATH` and each key of `plugin`, or `KeyMissing` when a key's variable is unset or too short to be given.
    fn given(&self, plugin: &PluginConfig) -> Result<Given, PluginFailure> {
        let mut env = Vec::new();
        let mut keys = Vec::new();
        for key in &plugin.keys {
            let value = (self.environment)(&key.env)
                .filter(|value| value.chars().count() >= MIN_KEY_CHARS)
                .ok_or(PluginFailure::KeyMissing)?;
            keys.push(value.clone());
            env.push((key.env.clone(), Secret(value)));
        }
        if let Some(path) = (self.environment)("PATH") {
            env.push(("PATH".to_owned(), Secret(path)));
        }
        Ok(Given { env, keys })
    }

    /// One call of `plugin` with `input` on its stdin, read by `read` with the values of its keys.
    async fn call<T>(
        &self,
        plugin: &PluginConfig,
        input: String,
        read: fn(&[u8], &[&str]) -> Result<T, BadAnswer>,
    ) -> Result<T, PluginFailure> {
        let answered = self.run(plugin, input, read).await;
        if let Err(failure) = &answered {
            self.say(plugin, failure);
        }
        answered
    }

    async fn run<T>(
        &self,
        plugin: &PluginConfig,
        input: String,
        read: fn(&[u8], &[&str]) -> Result<T, BadAnswer>,
    ) -> Result<T, PluginFailure> {
        let argv = plugin.command.clone().ok_or(PluginFailure::Failed)?;
        let given = self.given(plugin)?;
        let _held = self.slots.take(&plugin.id).await;
        let dir =
            workdir::working_dir(&self.dirs, &plugin.id).map_err(|_| PluginFailure::Failed)?;
        let call = Call {
            argv,
            env: given.env,
            dir,
            input: input.into_bytes(),
            timeout: Duration::from_secs(u64::from(plugin.timeout())),
        };
        let bytes = match process::call(call).await {
            Ended::Answered(bytes) => bytes,
            Ended::Failed => return Err(PluginFailure::Failed),
            Ended::TooLarge => return Err(PluginFailure::BadAnswer(BadAnswer::TooLarge)),
            Ended::TimedOut => return Err(PluginFailure::TimedOut),
        };
        let keys: Vec<&str> = given.keys.iter().map(String::as_str).collect();
        read(&bytes, &keys).map_err(PluginFailure::BadAnswer)
    }

    /// Logs that a call of `plugin` gave no answer: the plugin and the node's word for why, never a text of the
    /// command's or a value.
    fn say(&self, plugin: &PluginConfig, failure: &PluginFailure) {
        let why = match failure {
            PluginFailure::BadAnswer(BadAnswer::KeyInAnswer) => {
                "badAnswer: it held the value of a key it was given, and nothing of it was kept"
            }
            PluginFailure::BadAnswer(_) => "badAnswer",
            PluginFailure::KeyMissing => "keyMissing: a key's variable is unset or too short",
            PluginFailure::TimedOut => "timedOut",
            PluginFailure::Failed => "failed",
        };
        (self.log)(&format!(
            "agency: plugin {} gave no answer: {why}",
            plugin.id
        ));
    }
}

#[async_trait]
impl PluginRunner for CommandPlugins {
    async fn describe(&self, plugin: &PluginConfig) -> Result<Description, PluginFailure> {
        let input = canonical_of(&DescribeRequest::new()).map_err(|_| PluginFailure::Failed)?;
        self.call(plugin, input, read_describe).await
    }

    async fn read(
        &self,
        plugin: &PluginConfig,
        request: &ReadRequest,
    ) -> Result<ReadAnswer, PluginFailure> {
        let input = canonical_of(request).map_err(|_| PluginFailure::Failed)?;
        self.call(plugin, input, read_command_answer).await
    }
}

#[cfg(test)]
mod environment_properties;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod built_in_tests;
