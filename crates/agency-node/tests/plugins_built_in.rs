//! A plugin built into the node ("The plugins built into the node" of "Plugins" in docs/protocol.md): the node starts
//! only on an entry that names one it has, with the keys it uses and none of the words a command has, and refuses a
//! command whose id is the node's; `GET /api/plugins` lists it as the node's own with the node's own words; and its
//! `describe` is the one it gives.
use agency_adapters::files::DataDir;
use agency_adapters::memory::{MemoryDelivery, MemoryRootKeys, MemoryRuntime};
use agency_core::config::{Account, NodeConfig, PluginConfig, PluginKeyConfig};
use agency_core::ports::{BuiltInKey, BuiltInPlugin, ConfigStore, PluginFailure};
use agency_node::Overrides;
use agency_proto::plugin::{Description, Provider, ReadRequest};
use agency_proto::Id;
use async_trait::async_trait;
use std::sync::Arc;

const KEY_ENV: &str = "AGENCY_BUILT_IN_TEST_TOKEN";

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

struct Fake;

#[async_trait]
impl BuiltInPlugin for Fake {
    fn id(&self) -> Id {
        id("agency-fake")
    }
    fn label(&self) -> &str {
        "The node's fake"
    }
    fn reads(&self) -> &str {
        "Nothing, in the node's own words"
    }
    fn key_count(&self) -> usize {
        1
    }
    fn describe(&self) -> Description {
        serde_json::from_value(serde_json::json!({
            "plugins": ["agency-plugin/1"], "version": "7.0.0", "settings": [], "rules": []
        }))
        .unwrap()
    }
    async fn read(&self, _: &ReadRequest, _: &[BuiltInKey]) -> Result<Vec<u8>, PluginFailure> {
        Ok(br#"{"parts":[],"measures":[]}"#.to_vec())
    }
}

/// Opens a node whose `config.json` has `plugins`, with the fake built in.
fn open(plugins: Vec<PluginConfig>) -> anyhow::Result<(agency_node::Opened, tempfile::TempDir)> {
    let dir = tempfile::tempdir().unwrap();
    let data = DataDir::new(dir.path().join("node"));
    data.create_key().unwrap();
    let account = Account {
        id: id("alice"),
        label: "ALICE".into(),
    };
    let mut config = NodeConfig::new(
        "http://127.0.0.1:1",
        "127.0.0.1:1",
        account,
        "scrum",
    );
    config.plugins = plugins;
    data.save_config(&config).unwrap();
    let opened = agency_node::open(
        data,
        Overrides {
            runtime: Some(Arc::new(MemoryRuntime::default())),
            delivery: Some(Arc::new(MemoryDelivery::default())),
            root_keys: Some(Arc::new(MemoryRootKeys::default())),
            built_ins: Some(vec![Arc::new(Fake)]),
            plugin_environment: Some(Arc::new(|_| Some("a-key-long-enough".to_owned()))),
            ..Overrides::default()
        },
    )?;
    Ok((opened, dir))
}

fn fake_entry() -> PluginConfig {
    PluginConfig::built_in(id("agency-fake")).with_keys(vec![PluginKeyConfig::new("Token", KEY_ENV)])
}

fn refusal(plugins: Vec<PluginConfig>) -> String {
    match open(plugins) {
        Ok(_) => panic!("the node started"),
        Err(refused) => refused.to_string(),
    }
}

#[tokio::test]
async fn the_node_lists_a_built_in_plugin_as_its_own_with_its_own_words_and_describe() {
    let (opened, _dir) = open(vec![fake_entry()]).unwrap();
    opened.describe_plugins().await.unwrap();
    let list = agency_core::plugins::list(&opened.node, &|_| true).unwrap();
    assert_eq!(list.plugins.len(), 1);
    let listed = &list.plugins[0];
    assert_eq!(listed.id, id("agency-fake"));
    assert_eq!(listed.provider, Provider::Node);
    assert_eq!(listed.label, "The node's fake");
    assert_eq!(listed.reads, "Nothing, in the node's own words");
    assert_eq!(listed.version.as_deref(), Some("7.0.0"));
    assert!(!listed.is_on, "a built-in plugin is off until the owner switches it on");
    assert_eq!(listed.keys.as_ref().unwrap().len(), 1);
}

#[tokio::test]
async fn a_built_in_plugin_with_no_entry_is_not_listed_and_a_command_is_listed_as_one() {
    let command = PluginConfig::command(id("deps"), "Deps", "Alerts", vec!["/bin/true".into()]);
    let (opened, _dir) = open(vec![command]).unwrap();
    let list = agency_core::plugins::list(&opened.node, &|_| true).unwrap();
    assert_eq!(list.plugins.len(), 1);
    assert_eq!(list.plugins[0].provider, Provider::Command);
}

#[tokio::test]
async fn the_node_does_not_start_on_an_entry_it_cannot_take() {
    let command = |name: &str| {
        PluginConfig::command(id(name), "Mine", "Alerts", vec!["/bin/true".into()])
    };
    let cases = [
        (vec![command("agency-fake")], "plugins[0].id agency-fake begins agency-"),
        (
            vec![PluginConfig::built_in(id("agency-nothing"))],
            "names no plugin built into this node",
        ),
        (
            vec![PluginConfig::built_in(id("fake"))],
            "its id does not begin agency-",
        ),
        (
            vec![PluginConfig::built_in(id("agency-fake"))],
            "plugins[0].keys: this plugin uses 1 keys, not 0",
        ),
    ];
    for (plugins, words) in cases {
        let refused = refusal(plugins);
        assert!(refused.contains(words), "{words}: {refused}");
    }
}
