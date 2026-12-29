//! The owner's switches of the available plugins and their attachments to units ("Plugins" in docs/protocol.md, "The
//! routes"). What is available is `config.json`'s alone (`config::PluginConfig`): a request names a plugin by its id,
//! and nothing it carries becomes a command, an argument, an environment, a path or a key. The switches and the
//! attachments are the owner's own node's, kept in its data directory: never signed, never in the org definition.
//!
//! A plugin's version, settings and rules come from its last `describe` (`described`): a plugin the node could not
//! describe is listed without them, and an attachment that sets a setting or a limit of one is refused, since there is
//! no spec to check it against.
pub mod breakings;
mod broken;
pub mod built_in;
pub mod delivery_days;
pub mod delivery_waits;
mod described;
pub mod development;
mod kpi_sources;
mod kpi_starts;
pub mod node_numbers;
mod panels;
mod readings;
mod reads;
pub(crate) mod rule_requests;
mod specs;

pub use described::{describe_all, Descriptions};
pub(crate) use kpi_sources::kpi_gaps;
pub use kpi_sources::{
    link as link_kpi, list as kpi_sources, unlink as unlink_kpi, KeptSource, KpiSources,
};
pub use kpi_starts::{CountedFrom, LinkStart, LinkStarts};
pub(crate) use panels::Gap;
pub use panels::{org_plugins, unit_plugins};
pub use readings::{LastRead, Readings};
pub use reads::{read_due, reading, start_due, AttachmentOf, KeptAnswer, Reading};
pub use specs::fits;

use crate::config::{NodeConfig, PluginConfig};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use agency_proto::org::OrgDefinition;
use agency_proto::plugin::{
    Description, PluginAttachInput, PluginAttachment, PluginEntry, PluginKey, PluginList, Provider,
    UnitOf, DEFAULT_EVERY_SECONDS, MAX_ATTACHMENTS, MAX_EVERY_SECONDS, MIN_EVERY_SECONDS,
};
use agency_proto::Id;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// What the node keeps (`plugins/state.json`): the ids switched on, and every attachment, also of a unit the
/// definition no longer names (it comes back with the unit) and of a plugin `config.json` no longer has.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginState {
    pub on: BTreeSet<Id>,
    pub attachments: Vec<PluginAttachment>,
}

impl PluginState {
    fn with_switch(self, plugin: &Id, is_on: bool) -> Self {
        let on = self
            .on
            .into_iter()
            .filter(|one| one != plugin)
            .chain(is_on.then(|| plugin.clone()))
            .collect();
        Self { on, ..self }
    }

    /// The attachments of `org` whose plugin is on.
    fn on_in<'a>(&'a self, org: &'a Id) -> impl Iterator<Item = &'a PluginAttachment> + 'a {
        self.attachments
            .iter()
            .filter(move |one| &one.org == org && self.on.contains(&one.plugin))
    }

    /// The state without the attachment of `plugin` to `unit` of `org`.
    fn without(self, org: &Id, unit: &Id, plugin: &Id) -> Self {
        let attachments = self
            .attachments
            .into_iter()
            .filter(|one| !is_of(one, org, unit, plugin))
            .collect();
        Self {
            attachments,
            ..self
        }
    }
}

fn is_of(attachment: &PluginAttachment, org: &Id, unit: &Id, plugin: &Id) -> bool {
    &attachment.org == org && &attachment.unit == unit && &attachment.plugin == plugin
}

/// Whether the environment variable `env` of the node's process holds a key: the adapter that reads the environment
/// answers it, so that this crate never reads one.
pub type KeyLookup<'a> = &'a (dyn Fn(&str) -> bool + Sync);

/// `GET /api/plugins`: every available plugin in the order of `config.json`.
pub fn list(node: &Node, is_key_set: KeyLookup) -> Result<PluginList> {
    let config = node.config();
    let state = node.store().plugin_state()?;
    let plugins = config
        .plugins()
        .iter()
        .map(|plugin| entry(node, plugin, &state, is_key_set))
        .collect();
    Ok(PluginList { plugins })
}

/// The name of a plugin and the line on what it reads: a command's are its entry's, and a plugin built into the node
/// has them from the node (its entry has none).
pub(crate) fn words_of(node: &Node, plugin: &PluginConfig) -> (String, String) {
    let built_in = plugin
        .is_built_in()
        .then(|| node.built_ins().find(&plugin.id).cloned())
        .flatten();
    let label = plugin
        .label
        .clone()
        .or_else(|| built_in.as_ref().map(|one| one.label().to_owned()))
        .unwrap_or_else(|| plugin.id.to_string());
    let reads = plugin
        .reads
        .clone()
        .or_else(|| built_in.as_ref().map(|one| one.reads().to_owned()))
        .unwrap_or_default();
    (label, reads)
}

/// What the owner's client is told of one plugin: no command, no environment name and no value of a key; its version,
/// settings and rules are its last describe's.
fn entry(
    node: &Node,
    plugin: &PluginConfig,
    state: &PluginState,
    is_key_set: KeyLookup,
) -> PluginEntry {
    let keys = plugin
        .keys
        .iter()
        .map(|key| PluginKey {
            name: key.name.clone(),
            is_set: is_key_set(&key.env),
        })
        .collect();
    let described = node.plugin_descriptions().of(plugin);
    let (label, reads) = words_of(node, plugin);
    PluginEntry {
        id: plugin.id.clone(),
        label,
        reads,
        provider: if plugin.is_built_in() {
            Provider::Node
        } else {
            Provider::Command
        },
        is_on: state.on.contains(&plugin.id),
        version: described.as_ref().and_then(|one| one.version.clone()),
        keys: Some(keys),
        settings: described
            .as_ref()
            .map(|one| one.settings.clone())
            .unwrap_or_default(),
        rules: described
            .as_ref()
            .map(|one| one.rules.clone())
            .unwrap_or_default(),
        outputs: described.map(|one| one.outputs).unwrap_or_default(),
        attached_to: attached_to(node, &plugin.id, state),
    }
}

/// The units `plugin` is attached to that their definitions name now, at most `MAX_ATTACHMENTS`. A unit of an org whose
/// definition cannot be read is not named: it is not known to be there.
fn attached_to(node: &Node, plugin: &Id, state: &PluginState) -> Vec<UnitOf> {
    listed(&state.attachments, plugin, |org, unit| {
        node.store()
            .load_org_shared(org)
            .is_ok_and(|current| current.is_some_and(|current| names_unit(&current.body, unit)))
    })
}

/// The units of `attachments` of `plugin` for which `is_named(org, unit)`, at most `MAX_ATTACHMENTS`.
fn listed(
    attachments: &[PluginAttachment],
    plugin: &Id,
    is_named: impl Fn(&Id, &Id) -> bool,
) -> Vec<UnitOf> {
    attachments
        .iter()
        .filter(|one| &one.plugin == plugin && is_named(&one.org, &one.unit))
        .take(MAX_ATTACHMENTS)
        .map(|one| UnitOf {
            org: one.org.clone(),
            unit: one.unit.clone(),
        })
        .collect()
}

fn names_unit(org: &OrgDefinition, unit: &Id) -> bool {
    org.is_in_units() && org.units().any(|one| &one.id == unit)
}

fn available<'a>(config: &'a NodeConfig, plugin: &Id) -> Result<&'a PluginConfig> {
    config
        .plugin(plugin)
        .ok_or_else(|| Error::not_found(format!("no plugin {plugin} is available on this node")))
}

/// `POST /api/plugins/<plugin>/on|off`: the entry as it is then, also when it was so already.
pub async fn switch(
    node: &Node,
    plugin: &Id,
    is_on: bool,
    is_key_set: KeyLookup<'_>,
) -> Result<PluginEntry> {
    let config = node.config();
    let available = available(&config, plugin)?;
    let _guard = node.write_lock().lock().await;
    let state = node.store().plugin_state()?.with_switch(plugin, is_on);
    node.store().save_plugin_state(&state)?;
    Ok(entry(node, available, &state, is_key_set))
}

/// The org and the unit of an attachment: an org this node has, written in units, and a unit it names.
fn check_unit(node: &Node, org: &Id, unit: &Id) -> Result<()> {
    let is_named = node
        .store()
        .load_org_shared(org)?
        .is_some_and(|current| names_unit(&current.body, unit));
    if is_named {
        Ok(())
    } else {
        Err(Error::not_found(format!("no unit {unit} in org {org}")))
    }
}

/// The attachment `input` asks for, or why it cannot be made: its settings and limits are checked against `described`,
/// the plugin's last describe, and none fits when there is none. A plugin with keys takes no `settings` at all, not
/// even none.
fn attachment(
    org: &Id,
    unit: &Id,
    plugin: &PluginConfig,
    described: Option<&Description>,
    input: PluginAttachInput,
) -> Result<PluginAttachment> {
    if plugin.has_keys() && input.settings.is_some() {
        return Err(Error::bad_request(format!(
            "plugin {} has keys: its settings are in config.json and nowhere else",
            plugin.id
        )));
    }
    let settings = input.settings.unwrap_or_default();
    let limits = input.limits.unwrap_or_default();
    match described {
        Some(description) => fits(description, &settings, &limits)
            .map_err(|why| Error::bad_request(format!("plugin {}: {why}", plugin.id)))?,
        None if !settings.is_empty() => {
            return Err(Error::bad_request(format!(
                "plugin {} has not described its settings, so none can be checked",
                plugin.id
            )))
        }
        None if !limits.is_empty() => {
            return Err(Error::bad_request(format!(
                "plugin {} has not described its rules, so no limit can be checked",
                plugin.id
            )))
        }
        None => {}
    }
    let on_broken = input.on_broken.unwrap_or_default();
    let every_seconds = input.every_seconds.unwrap_or(DEFAULT_EVERY_SECONDS);
    if !(MIN_EVERY_SECONDS..=MAX_EVERY_SECONDS).contains(&every_seconds) {
        return Err(Error::bad_request(format!(
            "everySeconds is not {MIN_EVERY_SECONDS} to {MAX_EVERY_SECONDS}"
        )));
    }
    Ok(PluginAttachment {
        org: org.clone(),
        unit: unit.clone(),
        plugin: plugin.id.clone(),
        settings,
        limits,
        on_broken,
        every_seconds,
    })
}

/// `PUT /api/orgs/<org>/units/<unit>/plugins/<plugin>`: attaches the plugin, or replaces its attachment in the same
/// write. An org keeps at most `MAX_ATTACHMENTS`, counting those of units its definition no longer names.
pub async fn attach(
    node: &Node,
    org: &Id,
    unit: &Id,
    plugin: &Id,
    input: PluginAttachInput,
) -> Result<PluginAttachment> {
    let config = node.config();
    let available = available(&config, plugin)?;
    check_unit(node, org, unit)?;
    let described = node.plugin_descriptions().of(available);
    let made = attachment(org, unit, available, described.as_ref(), input)?;
    if made
        .on_broken
        .contains(&agency_proto::plugin::OnBroken::Request)
    {
        rule_requests::check_attachment(node, org, unit).await?;
    }
    let _guard = node.write_lock().lock().await;
    let rest = node.store().plugin_state()?.without(org, unit, plugin);
    let in_org = rest
        .attachments
        .iter()
        .filter(|one| &one.org == org)
        .count();
    if in_org >= MAX_ATTACHMENTS {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!("org {org} has {MAX_ATTACHMENTS} plugin attachments, the most it keeps"),
        ));
    }
    let attachments = rest.attachments.into_iter().chain([made.clone()]).collect();
    let state = PluginState {
        attachments,
        ..rest
    };
    node.store().save_plugin_state(&state)?;
    made_again(node, org, unit, plugin)?;
    broken::follow(node, &state)?;
    Ok(made)
}

/// An attachment made, made again or taken away: its kept answer, of settings that may no longer be its, goes, and so
/// does how its last read ended. When a read last ran the plugin for the unit stays, so that one made is read at once
/// unless a read ran it within 5 minutes.
fn made_again(node: &Node, org: &Id, unit: &Id, plugin: &Id) -> Result<()> {
    let which = AttachmentOf {
        org: org.clone(),
        unit: unit.clone(),
        plugin: plugin.clone(),
    };
    node.plugin_readings().forget(&which);
    node.store().remove_plugin_answer(&which)
}

/// `DELETE` on the same path: detaches the plugin, which is no error when it was not attached.
pub async fn detach(node: &Node, org: &Id, unit: &Id, plugin: &Id) -> Result<()> {
    let config = node.config();
    available(&config, plugin)?;
    check_unit(node, org, unit)?;
    let _guard = node.write_lock().lock().await;
    let state = node.store().plugin_state()?.without(org, unit, plugin);
    node.store().save_plugin_state(&state)?;
    kpi_sources::forget(node, org, unit, plugin)?;
    made_again(node, org, unit, plugin)?;
    broken::follow(node, &state)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(raw: &str) -> Id {
        Id::parse(raw).unwrap()
    }

    fn attached(org: &str, unit: &str, plugin: &str) -> PluginAttachment {
        PluginAttachment {
            org: id(org),
            unit: id(unit),
            plugin: id(plugin),
            settings: Default::default(),
            limits: vec![],
            on_broken: vec![],
            every_seconds: DEFAULT_EVERY_SECONDS,
        }
    }

    #[test]
    fn the_attachments_on_in_an_org_are_its_own_of_a_plugin_switched_on() {
        let state = PluginState {
            on: [id("deps")].into(),
            attachments: vec![
                attached("acme", "app", "deps"),
                attached("beta", "app", "deps"),
                attached("acme", "app", "uptime"),
            ],
        };
        let shown: Vec<_> = state.on_in(&id("acme")).cloned().collect();
        assert_eq!(shown, [attached("acme", "app", "deps")]);
    }

    #[test]
    fn the_units_listed_are_those_of_the_plugin_still_named_and_at_most_a_hundred() {
        let attachments: Vec<PluginAttachment> = (0..60)
            .flat_map(|n| {
                let unit = format!("u{n}");
                [
                    attached("acme", &unit, "uptime"),
                    attached("beta", &unit, "uptime"),
                ]
            })
            .chain([
                attached("acme", "app", "deps"),
                attached("acme", "gone", "uptime"),
            ])
            .collect();
        let units = listed(&attachments, &id("uptime"), |_, unit| {
            unit.as_str() != "gone"
        });
        assert_eq!(units.len(), MAX_ATTACHMENTS, "120 named, in two orgs");
        let few = listed(&attachments[..4], &id("uptime"), |org, _| {
            org.as_str() == "acme"
        });
        let orgs: Vec<&str> = few.iter().map(|one| one.org.as_str()).collect();
        assert_eq!(orgs, ["acme", "acme"], "only what is named");
        let gone = listed(&attachments[118..], &id("uptime"), |_, unit| {
            unit.as_str() != "gone"
        });
        assert_eq!(gone.len(), 2, "not the other plugin's, not a dropped unit");
    }
}
