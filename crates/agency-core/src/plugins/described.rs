//! The last `describe` of each available plugin ("Plugins" in docs/protocol.md): what `GET /api/plugins` lists as its
//! version, settings and rules, and what an attachment's settings and limits and an entry's settings are checked
//! against. The node describes every plugin when it starts, and one again when a read of it fails or before a read
//! once its entry has changed.
use super::specs::fits;
use crate::config::PluginConfig;
use crate::node::Node;
use crate::ports::PluginRunner;
use agency_proto::plugin::{Description, UnreadableReason};
use agency_proto::Id;
use std::collections::HashMap;
use std::sync::Mutex;

/// Kept in memory only, so a restart describes every plugin again. Each describe is kept with the entry it was called
/// for: once the entry changes, its plugin has no describe until it is described again. Only a describe that speaks
/// `agency-plugin/1` is kept, since the node runs no other.
#[derive(Default)]
pub struct Descriptions(Mutex<HashMap<Id, (PluginConfig, Description)>>);

impl Descriptions {
    /// The last describe of `plugin`, when it was called for the entry as it is now.
    pub fn of(&self, plugin: &PluginConfig) -> Option<Description> {
        let kept = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        kept.get(&plugin.id)
            .filter(|(entry, _)| entry == plugin)
            .map(|(_, description)| description.clone())
    }

    /// Keeps what `plugin` answered, or forgets its describe when it gave none the node runs.
    fn keep(&self, plugin: &PluginConfig, described: Option<Description>) {
        let mut kept = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match described.filter(Description::speaks_protocol) {
            Some(description) => kept.insert(plugin.id.clone(), (plugin.clone(), description)),
            None => kept.remove(&plugin.id),
        };
    }
}

/// Calls `describe` of every available plugin (as many at once as the runner takes) and keeps each answer; one that
/// could not be described keeps none, and the runner has logged why. Then the settings of each entry are checked
/// against its describe: `Err` names the first entry whose plugin does not take them (`plugins[n].settings`), which
/// stops the node from starting. An entry whose plugin could not be described is not checked, and is not read.
pub async fn describe_all(node: &Node, runner: &dyn PluginRunner) -> Result<(), String> {
    let config = node.config();
    let calls = config
        .plugins()
        .iter()
        .map(|plugin| async move { (plugin, runner.describe(plugin).await.ok()) });
    for (plugin, described) in futures_util::future::join_all(calls).await {
        node.plugin_descriptions().keep(plugin, described);
    }
    check_entries(config.plugins(), node.plugin_descriptions())
}

/// Describes `plugin` again and keeps what it answers: the describe when it speaks `agency-plugin/1`, otherwise why it
/// cannot be read (`failed` for one that speaks another exchange), and then it keeps none.
pub(super) async fn describe_again(
    node: &Node,
    runner: &dyn PluginRunner,
    plugin: &PluginConfig,
) -> Result<Description, UnreadableReason> {
    let described = runner.describe(plugin).await;
    let kept = described.clone().ok();
    node.plugin_descriptions().keep(plugin, kept);
    match described {
        Ok(description) if description.speaks_protocol() => Ok(description),
        Ok(_) => Err(UnreadableReason::Failed),
        Err(failure) => Err(failure.reason()),
    }
}

/// The settings of each entry of `plugins` against its describe in `descriptions`.
fn check_entries(plugins: &[PluginConfig], descriptions: &Descriptions) -> Result<(), String> {
    for (index, plugin) in plugins.iter().enumerate() {
        let (Some(settings), Some(description)) = (&plugin.settings, descriptions.of(plugin))
        else {
            continue;
        };
        fits(&description, settings, &[])
            .map_err(|why| format!("plugins[{index}].settings: {why}"))?;
    }
    Ok(())
}
