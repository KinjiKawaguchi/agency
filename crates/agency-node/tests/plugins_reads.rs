//! The reads of a plugin's attachments ("When it is read, and what is kept" in docs/protocol.md), with real commands:
//! an attachment of a plugin that is on is read when it is made and then every `everySeconds`; its last good answer is
//! kept for the account alone and a failed read never replaces it; a failed read describes the plugin again; settings
//! its current describe no longer takes are `settingsChanged`, and the command is not run; and nothing is read for a
//! plugin that is off or no longer available, or for a unit the definition no longer names; the reads of one pass do
//! not start together.
mod common;

use agency_core::config::{PluginConfig, PluginKeyConfig};
use agency_core::plugins::{reading, AttachmentOf, Reading};
use agency_proto::clock::Duration;
use agency_proto::plugin::UnreadableReason;
use common::guests::with_guest;
use common::plugins::{in_units, owner};
use common::{id, Running};
use reqwest::Method;
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use tempfile::TempDir;

const ATTACHED: &str = "/api/orgs/acme/units/app/plugins/deps";
const KEY_ENV: &str = "AGENCY_PLUGINS_READS_TEST_TOKEN";
const KEY_VALUE: &str = "reads-k3y-value";

/// Answers a describe from `describe.json`, and a read as the file `mode` says: `ok` (from `answer.json`), `bad` (not
/// JSON), `fail` (exit 1) or `slow` (past its second). Each call is noted in `calls`, and a read's request in `request`.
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
     esac ;;
esac
"#;

fn described(with_repos: bool) -> Value {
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

fn answer() -> Value {
    json!({ "parts": [{ "type": "text", "text": "2 critical" }], "measures": [{ "id": "critical", "value": "2" }] })
}

/// The plugin `deps`, reading `dir`, with a second to answer.
fn deps(dir: &Path) -> PluginConfig {
    let argv = [
        "/bin/sh",
        &dir.join("deps.sh").display().to_string(),
        &dir.display().to_string(),
    ]
    .map(str::to_owned)
    .to_vec();
    PluginConfig::command(id("deps"), "Deps", "Dependencies", argv).with_timeout_seconds(1)
}

fn set_mode(dir: &Path, mode: &str) {
    std::fs::write(dir.join("mode"), mode).unwrap();
}

/// Alice's node with `acme` in the units `product` and `app`, and `entry` (made from the plugin's directory) available,
/// described and on.
async fn with_plugin(entry: impl Fn(&Path) -> PluginConfig) -> (Running, TempDir) {
    let (alice, _) = with_guest().await;
    in_units(&alice, &["app"]);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("deps.sh"), SCRIPT).unwrap();
    std::fs::write(
        dir.path().join("describe.json"),
        described(true).to_string(),
    )
    .unwrap();
    std::fs::write(dir.path().join("answer.json"), answer().to_string()).unwrap();
    set_mode(dir.path(), "ok");
    let plugins = vec![entry(dir.path())];
    alice
        .node
        .update_config(|config| config.plugins = plugins)
        .unwrap();
    alice.describe_plugins().await.unwrap();
    let (status, on) = owner(&alice, Method::POST, "/api/plugins/deps/on", None).await;
    assert_eq!(status, 200, "{on}");
    (alice, dir)
}

/// `with_plugin` of `deps`, attached to `app` with its repositories and a limit, read every 300 seconds.
async fn attached() -> (Running, TempDir) {
    let (alice, dir) = with_plugin(deps).await;
    attach(&alice, json!({ "settings": { "repos": ["acme/app"] } })).await;
    (alice, dir)
}

async fn attach(alice: &Running, settings: Value) {
    let mut body = json!({ "limits": [{ "rule": "critical", "limit": "0" }], "everySeconds": 300 });
    body.as_object_mut()
        .unwrap()
        .extend(settings.as_object().unwrap().clone());
    let (status, made) = owner(alice, Method::PUT, ATTACHED, Some(body)).await;
    assert_eq!(status, 200, "{made}");
}

fn read_of(alice: &Running) -> Reading {
    let attachment = AttachmentOf {
        org: id("acme"),
        unit: id("app"),
        plugin: id("deps"),
    };
    reading(&alice.node, &attachment)
}

/// The calls noted since `from` calls were.
fn calls_since(dir: &Path, from: usize) -> Vec<String> {
    let calls = std::fs::read_to_string(dir.join("calls")).unwrap_or_default();
    calls.lines().skip(from).map(str::to_owned).collect()
}

fn calls(dir: &Path) -> usize {
    calls_since(dir, 0).len()
}

fn later(alice: &Running, seconds: i64) {
    alice.clock.advance(Duration::seconds(seconds));
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[tokio::test]
async fn an_attachment_is_read_when_made_then_every_interval_and_its_answer_kept_for_the_account_alone(
) {
    let (alice, dir) = attached().await;
    assert_eq!(alice.read_plugins().await, 1, "read when made");
    let request: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.path().join("request")).unwrap())
            .unwrap();
    assert_eq!(request["settings"], json!({ "repos": ["acme/app"] }));
    let read = read_of(&alice);
    assert_eq!(
        serde_json::to_value(&read.kept.unwrap().answer).unwrap(),
        answer()
    );
    assert_eq!(read.last.unwrap().failure, None);
    let answers = alice.data_dir().join("plugin-answers");
    for one in [
        answers.clone(),
        answers.join("acme"),
        answers.join("acme/app"),
    ] {
        assert_eq!(mode(&one), 0o700, "{}", one.display());
    }
    assert_eq!(mode(&answers.join("acme/app/deps.json")), 0o600);
    assert_eq!(alice.read_plugins().await, 0, "not due again yet");
    later(&alice, 299);
    assert_eq!(alice.read_plugins().await, 0);
    later(&alice, 1);
    assert_eq!(alice.read_plugins().await, 1, "due every 300 seconds");
}

/// Two plugins whose reads take no time, `deps` attached to `app` and `lint` to `product`, read in one pass: the second
/// read starts a second after the first, so the pass takes at least that.
#[tokio::test]
async fn the_reads_of_one_pass_do_not_start_together() {
    let (alice, dir) = attached().await;
    let lint = PluginConfig::command(
        id("lint"),
        "Lint",
        "Lint findings",
        deps(dir.path()).command.unwrap(),
    )
    .with_timeout_seconds(1);
    alice
        .node
        .update_config(|config| config.plugins.push(lint))
        .unwrap();
    alice.describe_plugins().await.unwrap();
    let (status, on) = owner(&alice, Method::POST, "/api/plugins/lint/on", None).await;
    assert_eq!(status, 200, "{on}");
    let body = json!({ "settings": { "repos": ["acme/product"] }, "everySeconds": 300 });
    let (status, made) = owner(
        &alice,
        Method::PUT,
        "/api/orgs/acme/units/product/plugins/lint",
        Some(body),
    )
    .await;
    assert_eq!(status, 200, "{made}");

    let started = std::time::Instant::now();
    assert_eq!(alice.read_plugins().await, 2);
    assert!(
        started.elapsed() >= std::time::Duration::from_secs(1),
        "the two reads started together"
    );
    assert_eq!(
        calls_since(dir.path(), 0)
            .iter()
            .filter(|call| *call == "read")
            .count(),
        2
    );
}

#[tokio::test]
async fn a_failed_read_keeps_the_last_good_answer_and_describes_the_plugin_again() {
    let (alice, dir) = attached().await;
    alice.read_plugins().await;
    let good = read_of(&alice).kept.unwrap();
    for (how, reason) in [
        ("bad", UnreadableReason::BadAnswer),
        ("fail", UnreadableReason::Failed),
        ("slow", UnreadableReason::TimedOut),
    ] {
        set_mode(dir.path(), how);
        later(&alice, 300);
        let before = calls(dir.path());
        assert_eq!(alice.read_plugins().await, 1, "{how}");
        assert_eq!(
            calls_since(dir.path(), before),
            ["read", "describe"],
            "{how}"
        );
        let read = read_of(&alice);
        assert_eq!(read.kept.as_ref(), Some(&good), "{how}: never replaced");
        assert_eq!(read.last.unwrap().failure, Some(reason), "{how}");
    }
    later(&alice, 299);
    assert_eq!(
        alice.read_plugins().await,
        0,
        "a failed read waits its interval too"
    );
}

#[tokio::test]
async fn settings_the_plugins_current_describe_does_not_take_are_settings_changed_and_not_run() {
    let (alice, dir) = attached().await;
    alice.read_plugins().await;
    let good = read_of(&alice).kept.unwrap();
    // The entry changes, so the plugin is described again before it is read, and its describe no longer has `repos`.
    std::fs::write(
        dir.path().join("describe.json"),
        described(false).to_string(),
    )
    .unwrap();
    let changed = deps(dir.path()).with_timeout_seconds(2);
    alice
        .node
        .update_config(|config| config.plugins = vec![changed])
        .unwrap();
    later(&alice, 300);
    let before = calls(dir.path());
    assert_eq!(alice.read_plugins().await, 1);
    assert_eq!(
        calls_since(dir.path(), before),
        ["describe"],
        "described, not run"
    );
    let read = read_of(&alice);
    assert_eq!(read.kept, Some(good));
    assert_eq!(
        read.last.unwrap().failure,
        Some(UnreadableReason::SettingsChanged)
    );
    // The owner attaches it again with settings it takes: it is read at once.
    attach(&alice, json!({ "settings": { "level": "high" } })).await;
    assert_eq!(alice.read_plugins().await, 1);
    assert_eq!(read_of(&alice).last.unwrap().failure, None);
}

#[tokio::test]
async fn nothing_is_read_for_a_plugin_off_or_no_longer_available_or_a_unit_no_longer_named() {
    let (alice, _dir) = attached().await;
    alice.read_plugins().await;
    owner(&alice, Method::POST, "/api/plugins/deps/off", None).await;
    later(&alice, 300);
    assert_eq!(alice.read_plugins().await, 0, "off");
    owner(&alice, Method::POST, "/api/plugins/deps/on", None).await;
    assert_eq!(alice.read_plugins().await, 1, "on again");
    in_units(&alice, &["web"]);
    later(&alice, 300);
    assert_eq!(
        alice.read_plugins().await,
        0,
        "a unit the definition no longer names"
    );
    in_units(&alice, &["app"]);
    alice
        .node
        .update_config(|config| config.plugins = vec![])
        .unwrap();
    assert_eq!(alice.read_plugins().await, 0, "no longer available");
}

#[tokio::test]
async fn detaching_takes_the_kept_answer_away_and_attaching_again_reads_at_once() {
    let (alice, _dir) = attached().await;
    alice.read_plugins().await;
    let kept = alice.data_dir().join("plugin-answers/acme/app/deps.json");
    assert!(kept.exists());
    let (status, _) = owner(&alice, Method::DELETE, ATTACHED, None).await;
    assert_eq!(status, 204);
    assert!(!kept.exists());
    assert_eq!(
        read_of(&alice),
        Reading {
            kept: None,
            last: None
        }
    );
    attach(&alice, json!({ "settings": { "repos": ["acme/app"] } })).await;
    assert_eq!(alice.read_plugins().await, 1, "read at once");
}

#[tokio::test]
async fn a_plugin_with_keys_is_sent_its_entrys_settings_and_never_a_key() {
    // SAFETY: no other test of this binary reads or writes this variable, and each test sets the same value.
    unsafe { std::env::set_var(KEY_ENV, KEY_VALUE) };
    let keyed = |dir: &Path| {
        let settings = serde_json::from_value(json!({ "repos": ["acme/keyed"] })).unwrap();
        deps(dir)
            .with_keys(vec![PluginKeyConfig::new("Token", KEY_ENV)])
            .with_settings(settings)
    };
    let (alice, dir) = with_plugin(keyed).await;
    attach(&alice, json!({})).await;
    assert_eq!(alice.read_plugins().await, 1);
    let request = std::fs::read_to_string(dir.path().join("request")).unwrap();
    let sent: Value = serde_json::from_str(&request).unwrap();
    assert_eq!(sent["settings"], json!({ "repos": ["acme/keyed"] }));
    assert!(!request.contains(KEY_VALUE), "{request}");
    assert_eq!(read_of(&alice).last.unwrap().failure, None);
}
