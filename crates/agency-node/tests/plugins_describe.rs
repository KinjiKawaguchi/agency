//! Each plugin's `describe` ("Plugins" in docs/protocol.md), called for real commands as `agency serve` calls it before
//! it listens: `GET /api/plugins` lists the version, settings and rules it gave; an attachment's settings and limits
//! are checked against it (400 for one it does not take, and none at all without a describe); an entry whose settings
//! its plugin does not take stops the node, naming it; and an entry that changes has no describe until it is
//! described again.
mod common;

use agency_core::config::{PluginConfig, PluginKeyConfig};
use common::guests::with_guest;
use common::plugins::{entry, in_units, owner};
use common::{id, Running};
use reqwest::Method;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use tempfile::TempDir;

/// The variable of the keyed plugin's key, set in this process and long enough to be passed.
const KEY_ENV: &str = "AGENCY_PLUGINS_DESCRIBE_TEST_TOKEN";
const KEY_VALUE: &str = "describe-k3y";

/// The describe of `deps`: two settings and one rule.
fn deps_described() -> Value {
    json!({
        "plugins": ["agency-plugin/1"],
        "version": "1.2.0",
        "settings": [
            { "name": "repos", "label": "Repositories", "kind": "lines" },
            { "name": "level", "label": "Level", "kind": "choice", "choices": ["low", "high"] }
        ],
        "rules": [
            { "id": "critical", "label": "Critical alerts", "kind": "atMost", "measure": "critical", "unit": "count" }
        ]
    })
}

/// A command that reads its request and answers `answer`, written into `dir` as `name`.
fn answering(dir: &Path, name: &str, answer: &Value) -> Vec<String> {
    let script = dir.join(name);
    let body = format!("#!/bin/sh\ncat >/dev/null\nprintf '%s' '{answer}'\n");
    std::fs::write(&script, body).unwrap();
    vec!["/bin/sh".into(), script.display().to_string()]
}

fn plugin(name: &str, argv: Vec<String>) -> PluginConfig {
    PluginConfig::command(id(name), name, "What it reads", argv)
}

/// Alice's node with `acme` in the units `product` and `app`, and the plugins `deps` (described), `old` (speaks
/// another exchange), `broken` (exits 1) and `keyed` (a key, and `settings` of its entry), all described.
async fn described(
    keyed_settings: BTreeMap<String, Value>,
) -> (Running, TempDir, anyhow::Result<()>) {
    let (alice, _) = with_guest().await;
    in_units(&alice, &["app"]);
    let dir = tempfile::tempdir().unwrap();
    // SAFETY: no other test of this binary reads or writes this variable, and each test sets the same value.
    unsafe { std::env::set_var(KEY_ENV, KEY_VALUE) };
    let settings = serde_json::from_value(json!(keyed_settings)).unwrap();
    let plugins = vec![
        plugin("deps", answering(dir.path(), "deps", &deps_described())),
        plugin(
            "old",
            answering(
                dir.path(),
                "old",
                &json!({ "plugins": ["agency-plugin/0"], "version": "0.9", "settings": [], "rules": [] }),
            ),
        ),
        plugin(
            "broken",
            vec!["/bin/sh".into(), "-c".into(), "exit 1".into()],
        ),
        plugin("keyed", answering(dir.path(), "keyed", &deps_described()))
            .with_keys(vec![PluginKeyConfig::new("Token", KEY_ENV)])
            .with_settings(settings),
    ];
    alice
        .node
        .update_config(|config| *config = config.clone().with_plugins(plugins))
        .unwrap();
    let result = alice.describe_plugins().await;
    (alice, dir, result)
}

fn repos(value: Value) -> BTreeMap<String, Value> {
    BTreeMap::from([("repos".to_owned(), value)])
}

#[tokio::test]
async fn the_list_has_what_each_describe_gave_and_nothing_for_a_plugin_not_described() {
    let (alice, _dir, started) = described(BTreeMap::new()).await;
    started.unwrap();
    let (status, list) = owner(&alice, Method::GET, "/api/plugins", None).await;
    assert_eq!(status, 200, "{list}");
    let deps = entry(&list, "deps");
    assert_eq!(deps["version"], "1.2.0");
    assert_eq!(deps["settings"], deps_described()["settings"]);
    assert_eq!(deps["rules"], deps_described()["rules"]);
    for name in ["old", "broken"] {
        let one = entry(&list, name);
        assert!(one.get("version").is_none(), "{one}");
        assert_eq!(
            (one["settings"].clone(), one["rules"].clone()),
            (json!([]), json!([])),
            "{name}"
        );
    }
}

#[tokio::test]
async fn an_attachment_takes_the_settings_and_limits_its_describe_takes_and_no_other() {
    let (alice, _dir, started) = described(BTreeMap::new()).await;
    started.unwrap();
    let path = "/api/orgs/acme/units/app/plugins/deps";
    let fitting = json!({
        "settings": { "repos": ["acme/app"], "level": "high" },
        "limits": [{ "rule": "critical", "limit": "0" }],
        "onBroken": ["mark"]
    });
    let (status, made) = owner(&alice, Method::PUT, path, Some(fitting.clone())).await;
    assert_eq!(status, 200, "{made}");
    assert_eq!(
        (made["settings"].clone(), made["limits"].clone()),
        (fitting["settings"].clone(), fitting["limits"].clone())
    );
    let refused = [
        json!({ "settings": { "token": "abc" } }),
        json!({ "settings": { "repos": "hidden-value" } }),
        json!({ "settings": { "level": "medium" } }),
        json!({ "limits": [{ "rule": "high", "limit": "1" }] }),
        json!({ "limits": [{ "rule": "critical", "limit": "1" }, { "rule": "critical", "limit": "2" }] }),
    ];
    for body in refused {
        let (status, answer) = owner(&alice, Method::PUT, path, Some(body.clone())).await;
        assert_eq!(status, 400, "{body}: {answer}");
        assert!(
            !answer.to_string().contains("hidden-value"),
            "never the value: {answer}"
        );
    }
    let old = "/api/orgs/acme/units/app/plugins/old";
    for body in [
        json!({ "settings": { "repos": ["acme/app"] } }),
        json!({ "limits": [{ "rule": "critical", "limit": "0" }] }),
    ] {
        assert_eq!(
            owner(&alice, Method::PUT, old, Some(body.clone())).await.0,
            400,
            "a plugin of another exchange has no spec: {body}"
        );
    }
    assert_eq!(
        owner(&alice, Method::PUT, old, Some(json!({}))).await.0,
        200
    );
}

#[tokio::test]
async fn an_entry_whose_settings_its_plugin_does_not_take_stops_the_node_naming_it() {
    let (_alice, _dir, started) = described(repos(json!("not lines"))).await;
    let refusal = started.unwrap_err().to_string();
    assert!(refusal.starts_with("plugins[3].settings: "), "{refusal}");
    assert!(!refusal.contains("not lines"), "never the value: {refusal}");
    let (_alice, _dir, started) =
        described(BTreeMap::from([("other".to_owned(), json!("x"))])).await;
    assert!(started
        .unwrap_err()
        .to_string()
        .starts_with("plugins[3].settings: "));
    let (_alice, _dir, started) = described(repos(json!(["acme/app"]))).await;
    started.unwrap();
}

#[tokio::test]
async fn an_entry_that_changes_has_no_describe_until_it_is_described_again() {
    let (alice, dir, started) = described(BTreeMap::new()).await;
    started.unwrap();
    alice
        .node
        .update_config(|config| {
            let mut list = config.plugins().to_vec();
            list[0] = plugin("deps", answering(dir.path(), "deps2", &deps_described()));
            *config = config.clone().with_plugins(list)
        })
        .unwrap();
    let (_, list) = owner(&alice, Method::GET, "/api/plugins", None).await;
    assert!(entry(&list, "deps").get("version").is_none(), "{list}");
    let path = "/api/orgs/acme/units/app/plugins/deps";
    let body = json!({ "settings": { "repos": ["acme/app"] } });
    assert_eq!(
        owner(&alice, Method::PUT, path, Some(body.clone())).await.0,
        400
    );
    alice.describe_plugins().await.unwrap();
    assert_eq!(owner(&alice, Method::PUT, path, Some(body)).await.0, 200);
}

#[tokio::test]
async fn a_plugin_that_no_longer_describes_has_no_describe() {
    let (alice, dir, started) = described(BTreeMap::new()).await;
    started.unwrap();
    std::fs::write(dir.path().join("deps"), "#!/bin/sh\nexit 1\n").unwrap();
    alice.describe_plugins().await.unwrap();
    let (_, list) = owner(&alice, Method::GET, "/api/plugins", None).await;
    let deps = entry(&list, "deps");
    assert!(deps.get("version").is_none(), "{deps}");
    assert_eq!(deps["settings"], json!([]));
    let path = "/api/orgs/acme/units/app/plugins/deps";
    let body = json!({ "settings": { "repos": ["acme/app"] } });
    assert_eq!(owner(&alice, Method::PUT, path, Some(body)).await.0, 400);
}

#[tokio::test]
async fn the_label_and_reads_listed_are_the_entrys_even_when_a_describe_gives_its_own() {
    let (alice, dir, started) = described(BTreeMap::new()).await;
    started.unwrap();
    let mut own = deps_described();
    own["version"] = json!("2.0.0");
    own["label"] = json!("A label of the describe");
    own["reads"] = json!("What the describe says it reads");
    answering(dir.path(), "deps", &own);
    alice.describe_plugins().await.unwrap();
    let (_, list) = owner(&alice, Method::GET, "/api/plugins", None).await;
    let deps = entry(&list, "deps");
    assert_eq!(
        deps["version"], "2.0.0",
        "the new describe was taken: {deps}"
    );
    assert_eq!(
        (deps["label"].clone(), deps["reads"].clone()),
        (json!("deps"), json!("What it reads")),
        "{deps}"
    );
}
