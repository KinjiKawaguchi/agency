//! The runner of every plugin of the node: a command of `config.json` is run as `agency-plugin/1` says, and a plugin
//! built into the node is called in the node's own process.
use super::{BuiltInRunner, CommandPlugins};
use agency_core::config::PluginConfig;
use agency_core::ports::{PluginFailure, PluginRunner};
use agency_proto::plugin::{Description, ReadAnswer, ReadRequest};
use async_trait::async_trait;

pub struct Plugins {
    commands: CommandPlugins,
    built_ins: BuiltInRunner,
}

impl Plugins {
    pub fn new(commands: CommandPlugins, built_ins: BuiltInRunner) -> Self {
        Self {
            commands,
            built_ins,
        }
    }
}

#[async_trait]
impl PluginRunner for Plugins {
    async fn describe(&self, plugin: &PluginConfig) -> Result<Description, PluginFailure> {
        if plugin.is_built_in() {
            return self.built_ins.describe(plugin);
        }
        self.commands.describe(plugin).await
    }

    async fn read(
        &self,
        plugin: &PluginConfig,
        request: &ReadRequest,
    ) -> Result<ReadAnswer, PluginFailure> {
        if plugin.is_built_in() {
            return self.built_ins.read(plugin, request).await;
        }
        self.commands.read(plugin, request).await
    }
}
