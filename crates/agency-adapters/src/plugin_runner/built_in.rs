//! The plugins built into the node, called in the node's own process ("The plugins built into the node" of "Plugins"
//! in docs/protocol.md). A process gave a command its bounds; this gives them back to a function: a call is its own
//! task, so that a panic in it is `failed` and never ends the node; it is cancelled after 20 seconds, and its plugin's
//! place comes back only when the task has ended (`spec/plugin-slots/BuiltInSlot.tla` is the model of this); the key
//! values are held in a type that prints nothing; and the answer is read exactly as a command's is.
use crate::Log;
use agency_core::config::PluginConfig;
use agency_core::plugins::built_in::BuiltIns;
use agency_core::ports::{BuiltInKey, BuiltInPlugin, PluginFailure};
use agency_proto::canonical::canonical_of;
use agency_proto::plugin::{
    read_answer, read_describe, BadAnswer, Description, ReadAnswer, ReadRequest, MIN_KEY_CHARS,
};
use agency_proto::Id;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::OwnedMutexGuard;

/// How long a call may take: the default of a command.
pub const CALL_SECONDS: u64 = 20;

/// Where the values of the node's environment variables come from: the node's process, or a test's.
pub type SharedEnvironment = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

pub struct BuiltInRunner {
    plugins: BuiltIns,
    environment: SharedEnvironment,
    places: Mutex<HashMap<Id, Arc<tokio::sync::Mutex<()>>>>,
    pub(super) limit: Duration,
    log: Arc<Log>,
}

impl BuiltInRunner {
    pub fn new(plugins: BuiltIns, environment: SharedEnvironment, log: Log) -> Self {
        Self {
            plugins,
            environment,
            places: Mutex::new(HashMap::new()),
            limit: Duration::from_secs(CALL_SECONDS),
            log: Arc::new(log),
        }
    }

    /// The same, with `limit` in place of the 20 seconds, for a test that cannot wait that long.
    pub fn with_limit(self, limit: Duration) -> Self {
        Self { limit, ..self }
    }

    fn plugin(&self, entry: &PluginConfig) -> Result<Arc<dyn BuiltInPlugin>, PluginFailure> {
        self.plugins
            .find(&entry.id)
            .cloned()
            .ok_or(PluginFailure::Failed)
    }

    /// What the plugin takes and offers, read through the same checks as a command's `describe`.
    pub fn describe(&self, entry: &PluginConfig) -> Result<Description, PluginFailure> {
        let plugin = self.plugin(entry)?;
        let bytes = canonical_of(&plugin.describe()).map_err(|_| PluginFailure::Failed)?;
        read_describe(bytes.as_bytes(), &[]).map_err(PluginFailure::BadAnswer)
    }

    /// One read: the key values of the entry, the plugin's place, a task of its own that ends within the limit, and
    /// its answer read as a command's is.
    pub async fn read(
        &self,
        entry: &PluginConfig,
        request: &ReadRequest,
    ) -> Result<ReadAnswer, PluginFailure> {
        let answered = self.run(entry, request).await;
        if let Err(failure) = &answered {
            self.say(entry, failure);
        }
        answered
    }

    /// The value of each key of `entry`, or `KeyMissing` when a variable is unset or too short to be given.
    fn keys(&self, entry: &PluginConfig) -> Result<(Vec<BuiltInKey>, Vec<String>), PluginFailure> {
        let mut given = Vec::new();
        let mut values = Vec::new();
        for key in &entry.keys {
            let value = (self.environment)(&key.env)
                .filter(|value| value.chars().count() >= MIN_KEY_CHARS)
                .ok_or(PluginFailure::KeyMissing)?;
            values.push(value.clone());
            given.push(BuiltInKey::new(value));
        }
        Ok((given, values))
    }

    /// Waits for the plugin's place: one call of a plugin at a time.
    async fn place(&self, id: &Id) -> OwnedMutexGuard<()> {
        let place = {
            let mut places = self
                .places
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            Arc::clone(places.entry(id.clone()).or_default())
        };
        place.lock_owned().await
    }

    async fn run(
        &self,
        entry: &PluginConfig,
        request: &ReadRequest,
    ) -> Result<ReadAnswer, PluginFailure> {
        let plugin = self.plugin(entry)?;
        let (keys, values) = self.keys(entry)?;
        let held = self.place(&entry.id).await;
        let request = request.clone();
        // The place is held by the task itself: it comes back when the task has ended, however the caller ends.
        let mut task = tokio::spawn(async move {
            let _held = held;
            plugin.read(&request, &keys).await
        });
        let ended = match tokio::time::timeout(self.limit, &mut task).await {
            Ok(joined) => joined,
            Err(_) => {
                task.abort();
                // Waits for the cancel to be done, so that no second call is made beside one that has not ended.
                let _ = task.await;
                return Err(PluginFailure::TimedOut);
            }
        };
        let bytes = ended.map_err(|_| PluginFailure::Failed)??;
        let keys: Vec<&str> = values.iter().map(String::as_str).collect();
        read_answer(&bytes, &keys).map_err(PluginFailure::BadAnswer)
    }

    /// Logs that a call of `entry` gave no answer: the plugin and the node's word for why, never a text of the
    /// plugin's or a value.
    fn say(&self, entry: &PluginConfig, failure: &PluginFailure) {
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
            entry.id
        ));
    }
}
