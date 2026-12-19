//! A plugin with real commands for the tests of its reads and panels: `deps`, a `/bin/sh` script that answers a
//! describe and a read as files beside it say, and notes each call.
use super::guests::{with_guest, with_guest_and_runtime, Runtime};
use super::plugins::{in_units, owner};
use super::{id, Running};
use agency_core::config::PluginConfig;
use agency_core::plugins::{reading, AttachmentOf, Reading};
use agency_proto::clock::Duration;
use reqwest::Method;
use serde_json::{json, Value};
use std::path::Path;
use tempfile::TempDir;

pub const ATTACHED: &str = "/api/orgs/acme/units/app/plugins/deps";
pub const KEY_ENV: &str = "AGENCY_PLUGINS_READS_TEST_TOKEN";
pub const KEY_VALUE: &str = "reads-k3y-value";

/// Answers a describe from `describe.json`, and a read as the file `mode` says: `ok` (from `answer.json`), `bad` (not
/// JSON), `fail` (exit 1), `slow` (past its second) or `late` (from `answer.json` after a second, noted as
/// `answered`). Each call is noted in `calls`, and a read's request in `request`.
const SCRIPT: &str = r#"dir="$1"
request=$(cat)
case "$request" in
  *'"op":"describe"'*) echo describe >> "$dir/calls"; cat "$dir/describe.json" ;;
  *) echo read >> "$dir/calls"; printf '%s' "$request" > "$dir/request"
     case "$(cat "$dir/mode")" in
       ok) cat "$dir/answer.json" ;;
       bad) printf 'not json' ;;
       fail) exit 1 ;;
       slow) sleep 5 ;;
       late) sleep 1; cat "$dir/answer.json"; echo answered >> "$dir/calls" ;;
     esac ;;
esac
"#;

pub fn described(with_repos: bool) -> Value {
    let repos = json!({ "name": "repos", "label": "Repositories", "kind": "lines" });
    let level =
        json!({ "name": "level", "label": "Level", "kind": "choice", "choices": ["low", "high"] });
    let settings = if with_repos {
        vec![repos, level]
    } else {
        vec![level]
    };
    json!({
        "plugins": ["agency-plugin/1"],
        "version": "1.0.0",
        "settings": settings,
        "rules": [{ "id": "critical", "label": "Critical", "kind": "atMost", "measure": "critical", "unit": "count" }]
    })
}

pub fn answer() -> Value {
    json!({ "parts": [{ "type": "text", "text": "2 critical" }], "measures": [{ "id": "critical", "value": "2" }] })
}

/// The plugin `deps`, reading `dir`, with a second to answer.
pub fn deps(dir: &Path) -> PluginConfig {
    let argv = [
        "/bin/sh",
        &dir.join("deps.sh").display().to_string(),
        &dir.display().to_string(),
    ]
    .map(str::to_owned)
    .to_vec();
    PluginConfig::command(id("deps"), "Deps", "Dependencies", argv).with_timeout_seconds(1)
}

pub fn set_mode(dir: &Path, mode: &str) {
    std::fs::write(dir.join("mode"), mode).unwrap();
}

/// The plugin's script, describe and answer in `dir`, reading `ok`.
pub fn plugin_files(dir: &Path) {
    std::fs::write(dir.join("deps.sh"), SCRIPT).unwrap();
    std::fs::write(dir.join("describe.json"), described(true).to_string()).unwrap();
    std::fs::write(dir.join("answer.json"), answer().to_string()).unwrap();
    set_mode(dir, "ok");
}

/// Alice's node with `acme` in the units `product` and `app`, and `entry` (made from the plugin's directory) available,
/// described and on.
pub async fn with_plugin(entry: impl Fn(&Path) -> PluginConfig) -> (Running, TempDir) {
    let (alice, _) = with_guest().await;
    let dir = plugin_on(&alice, entry).await;
    (alice, dir)
}

/// `with_plugin`, with the state of the team's runtime: the node's own writes to it are scripted and read there.
pub async fn with_plugin_and_runtime(
    entry: impl Fn(&Path) -> PluginConfig,
) -> (Running, TempDir, Runtime) {
    let (alice, _, runtime) = with_guest_and_runtime().await;
    let dir = plugin_on(&alice, entry).await;
    (alice, dir, runtime)
}

/// `alice`'s org moved to units, and `entry` available, described and on, as `with_plugin` says.
pub async fn plugin_on(alice: &Running, entry: impl Fn(&Path) -> PluginConfig) -> TempDir {
    in_units(alice, &["app"]);
    let dir = tempfile::tempdir().unwrap();
    plugin_files(dir.path());
    let plugins = vec![entry(dir.path())];
    alice
        .node
        .update_config(|config| *config = config.clone().with_plugins(plugins))
        .unwrap();
    alice.describe_plugins().await.unwrap();
    let (status, on) = owner(alice, Method::POST, "/api/plugins/deps/on", None).await;
    assert_eq!(status, 200, "{on}");
    dir
}

/// `with_plugin` of `deps`, attached to `app` with its repositories and a limit, read every 300 seconds.
pub async fn attached() -> (Running, TempDir) {
    let (alice, dir) = with_plugin(deps).await;
    attach(&alice, json!({ "settings": { "repos": ["acme/app"] } })).await;
    (alice, dir)
}

pub async fn attach(alice: &Running, settings: Value) {
    let mut body = json!({ "limits": [{ "rule": "critical", "limit": "0" }], "everySeconds": 300 });
    body.as_object_mut()
        .unwrap()
        .extend(settings.as_object().unwrap().clone());
    let (status, made) = owner(alice, Method::PUT, ATTACHED, Some(body)).await;
    assert_eq!(status, 200, "{made}");
}

pub fn read_of(alice: &Running) -> Reading {
    let attachment = AttachmentOf {
        org: id("acme"),
        unit: id("app"),
        plugin: id("deps"),
    };
    reading(&alice.node, &attachment)
}

/// The calls noted since `from` calls were.
pub fn calls_since(dir: &Path, from: usize) -> Vec<String> {
    let calls = std::fs::read_to_string(dir.join("calls")).unwrap_or_default();
    calls.lines().skip(from).map(str::to_owned).collect()
}

pub fn calls(dir: &Path) -> usize {
    calls_since(dir, 0).len()
}

pub fn later(alice: &Running, seconds: i64) {
    alice.clock.advance(Duration::seconds(seconds));
}
