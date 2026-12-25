//! `plugins` of `config.json` is checked when the node starts ("Plugins" in docs/protocol.md): an entry it cannot take
//! stops it, naming the entry, and a member no entry has (an `args`, an `env` of its own) is refused as any setting the
//! node does not know is.
use agency_adapters::files::DataDir;
use agency_core::config::{Account, NodeConfig, PluginConfig, PluginKeyConfig};
use agency_core::ports::ConfigStore;
use agency_node::Overrides;
use agency_proto::plugin::SettingValue;
use agency_proto::Id;
use std::collections::BTreeMap;

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn plugin(name: &str) -> PluginConfig {
    PluginConfig::command(
        id(name),
        "Uptime",
        "Whether an address answers",
        vec!["/bin/uptime".into()],
    )
}

fn opened(data: DataDir) -> Result<(), String> {
    agency_node::open(data, Overrides::default())
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn data_dir(dir: &tempfile::TempDir) -> DataDir {
    let data = DataDir::new(dir.path().join("node"));
    data.create_key().unwrap();
    data
}

/// Opens a node whose plugins are `plugins`, and says why it did not start, if it did not.
fn open_with(plugins: Vec<PluginConfig>) -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(&dir);
    let account = Account {
        id: id("alice"),
        label: "ALICE".into(),
    };
    let config = NodeConfig::new("http://127.0.0.1:1", "127.0.0.1:1", account, "scrum")
        .with_plugins(plugins);
    data.save_config(&config).unwrap();
    opened(data)
}

#[tokio::test]
async fn an_entry_the_node_cannot_take_stops_it_and_names_the_entry() {
    let bad = plugin("deps").with_keys(vec![PluginKeyConfig::new("Token", "lower_case")]);
    let error = open_with(vec![plugin("uptime"), bad]).unwrap_err();
    assert!(
        error.starts_with("plugins[1].keys[0].env is not a variable name"),
        "{error}"
    );
    let error = open_with(vec![plugin("uptime"), plugin("uptime")]).unwrap_err();
    assert!(
        error.starts_with("plugins[1].id uptime is given twice"),
        "{error}"
    );
}

#[tokio::test]
async fn a_maintenance_entry_whose_host_is_off_the_internet_stops_the_node() {
    let entry = |origin: &str| {
        PluginConfig::built_in(id("agency-maintenance"))
            .with_keys(vec![PluginKeyConfig::new("GitHub token", "GITHUB_TOKEN")])
            .with_settings(BTreeMap::from([(
                "api-origin".to_owned(),
                SettingValue::Text(origin.to_owned()),
            )]))
    };
    for off in ["https://127.0.0.1", "https://localhost", "https://[::1]"] {
        let error = open_with(vec![entry(off)]).unwrap_err();
        assert_eq!(
            error,
            "plugins[0].settings.api-origin names an address that is not on the public internet",
            "{off}"
        );
    }
    let error = open_with(vec![entry("http://ghe.example.com")]).unwrap_err();
    assert!(
        error.starts_with("plugins[0].settings.api-origin is not an https origin"),
        "{error}"
    );
    assert_eq!(open_with(vec![entry("https://ghe.example.com")]), Ok(()));
    assert_eq!(
        open_with(vec![entry("https://ghe.example.com/api/v3")]),
        Ok(())
    );
    for other_path in [
        "https://ghe.example.com/api/v4",
        "https://ghe.example.com/api/v3?x=1",
        "https://user@ghe.example.com/api/v3",
    ] {
        let error = open_with(vec![entry(other_path)]).unwrap_err();
        assert!(
            error.starts_with("plugins[0].settings.api-origin is not an https origin"),
            "{error}"
        );
        assert!(
            !error.contains("ghe.example") && !error.contains("user@"),
            "{error}"
        );
    }
}

#[tokio::test]
async fn entries_it_can_take_start_it() {
    let keyed = plugin("deps").with_keys(vec![PluginKeyConfig::new("Token", "DEPS_TOKEN")]);
    assert_eq!(open_with(vec![plugin("uptime"), keyed]), Ok(()));
    assert_eq!(open_with(vec![]), Ok(()));
}

#[tokio::test]
async fn a_member_no_entry_has_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(&dir);
    let account = Account {
        id: id("alice"),
        label: "ALICE".into(),
    };
    let config = NodeConfig::new("http://127.0.0.1:1", "127.0.0.1:1", account, "scrum")
        .with_plugins(vec![plugin("uptime")]);
    data.save_config(&config).unwrap();
    let path = dir.path().join("node/config.json");
    let mut written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    written["plugins"][0]["args"] = serde_json::json!(["--all"]);
    std::fs::write(&path, written.to_string()).unwrap();
    let error = opened(data).unwrap_err();
    assert!(error.contains("args"), "{error}");
}
