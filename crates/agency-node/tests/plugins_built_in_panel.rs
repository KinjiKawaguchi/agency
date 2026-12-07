//! A plugin built into the node, switched on and attached to a unit as any plugin is: its panel carries the node's own
//! name and line on what it reads (its entry has none), and the parts its read gave.
mod common;

use agency_core::config::{PluginConfig, PluginKeyConfig};
use agency_core::plugins::{switch, attach, unit_plugins};
use agency_proto::plugin::PluginAttachInput;
use common::built_in_fake::Fake;
use common::plugins::in_units;
use common::{id, memory_runtime, node_with_built_ins};
use std::sync::Arc;

#[tokio::test]
async fn the_panel_of_a_built_in_plugin_has_the_nodes_words_and_what_it_read() {
    let (runtime, _) = memory_runtime();
    let alice = node_with_built_ins(
        "alice",
        runtime,
        vec![Arc::new(Fake)],
        Arc::new(|_| Some("a-key-long-enough".to_owned())),
    )
    .await;
    agency_core::orgs::create(&alice.node, id("acme"), "Acme".into()).unwrap();
    in_units(&alice, &["app"]);
    let entry = PluginConfig::built_in(id("agency-fake"))
        .with_keys(vec![PluginKeyConfig::new("Token", "FAKE_TOKEN")]);
    alice
        .node
        .update_config(|config| config.plugins = vec![entry])
        .unwrap();
    alice.describe_plugins().await.unwrap();
    switch(&alice.node, &id("agency-fake"), true, &|_| true)
        .await
        .unwrap();
    let input = PluginAttachInput {
        settings: None,
        limits: None,
        on_broken: None,
        every_seconds: Some(300),
    };
    attach(&alice.node, &id("acme"), &id("app"), &id("agency-fake"), input)
        .await
        .unwrap();
    assert_eq!(alice.read_plugins().await, 1);

    let panels = unit_plugins(&alice.node, &id("acme"), &id("app")).unwrap().panels;
    assert_eq!(panels.len(), 1);
    assert_eq!(panels[0].label, "The node's fake");
    assert_eq!(panels[0].reads, "Nothing, in the node's own words");
    assert_eq!(panels[0].parts.as_ref().map(Vec::len), Some(1));
}
