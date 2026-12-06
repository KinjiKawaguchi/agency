//! The reads of a plugin's attachments ("When it is read, and what is kept" in docs/protocol.md), with real commands:
//! an attachment of a plugin that is on is read when it is made and then every `everySeconds`; its last good answer is
//! kept for the account alone and a failed read never replaces it; a failed read describes the plugin again; settings
//! its current describe no longer takes are `settingsChanged`, and the command is not run; and nothing is read for a
//! plugin that is off or no longer available, or for a unit the definition no longer names; the reads of one pass do
//! not start together; and what a plugin answers is in no log, error, `agency status`, push notice or federation.
mod common;

use agency_core::config::{PluginConfig, PluginKeyConfig};
use agency_core::plugins::{reading, AttachmentOf, Reading};
use agency_core::read_auth::sign_read;
use agency_core::views::refresh;
use agency_proto::clock::Duration;
use agency_proto::plugin::UnreadableReason;
use common::guests::with_guest;
use common::plugins::{in_units, owner};
use common::{id, joined_bob, Running};
use reqwest::Method;
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use tempfile::TempDir;

const ATTACHED: &str = "/api/orgs/acme/units/app/plugins/deps";
const KEY_ENV: &str = "AGENCY_PLUGINS_READS_TEST_TOKEN";
const KEY_VALUE: &str = "reads-k3y-value";

/// Answers a describe from `describe.json`, and a read as the file `mode` says: `ok` (from `answer.json`), `bad` (not
/// JSON), `fail` (exit 1), `slow` (past its second) or `late` (from `answer.json` after a second, noted as `answered`). Each call is noted in `calls`, and a read's request in `request`.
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

/// The plugin's script, describe and answer in `dir`, reading `ok`.
fn plugin_files(dir: &Path) {
    std::fs::write(dir.join("deps.sh"), SCRIPT).unwrap();
    std::fs::write(dir.join("describe.json"), described(true).to_string()).unwrap();
    std::fs::write(dir.join("answer.json"), answer().to_string()).unwrap();
    set_mode(dir, "ok");
}

/// Alice's node with `acme` in the units `product` and `app`, and `entry` (made from the plugin's directory) available,
/// described and on.
async fn with_plugin(entry: impl Fn(&Path) -> PluginConfig) -> (Running, TempDir) {
    let (alice, _) = with_guest().await;
    let dir = plugin_on(&alice, entry).await;
    (alice, dir)
}

/// `alice`'s org moved to units, and `entry` available, described and on, as `with_plugin` says.
async fn plugin_on(alice: &Running, entry: impl Fn(&Path) -> PluginConfig) -> TempDir {
    in_units(alice, &["app"]);
    let dir = tempfile::tempdir().unwrap();
    plugin_files(dir.path());
    let plugins = vec![entry(dir.path())];
    alice
        .node
        .update_config(|config| config.plugins = plugins)
        .unwrap();
    alice.describe_plugins().await.unwrap();
    let (status, on) = owner(alice, Method::POST, "/api/plugins/deps/on", None).await;
    assert_eq!(status, 200, "{on}");
    dir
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

fn reads(dir: &Path) -> usize {
    calls_since(dir, 0)
        .iter()
        .filter(|call| *call == "read")
        .count()
}

/// Waits until `check` holds, for at most 20 seconds.
async fn until(what: &str, check: impl Fn() -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !check() {
        assert!(
            std::time::Instant::now() < deadline,
            "{what}: not within 20 s"
        );
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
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
    // The owner attaches it again with settings it takes: it is read once 5 minutes have passed since the describe.
    attach(&alice, json!({ "settings": { "level": "high" } })).await;
    assert_eq!(alice.read_plugins().await, 0, "the describe ran the plugin");
    later(&alice, 300);
    assert_eq!(alice.read_plugins().await, 1);
    assert_eq!(read_of(&alice).last.unwrap().failure, None);
}

#[tokio::test]
async fn a_plugin_whose_describe_no_longer_speaks_agency_plugin_1_is_not_run() {
    let (alice, dir) = attached().await;
    alice.read_plugins().await;
    let good = read_of(&alice).kept.unwrap();
    // The entry changes, so the plugin is described again before it is read, and it now speaks another exchange.
    let mut other = described(true);
    other["plugins"] = json!(["agency-plugin/0"]);
    std::fs::write(dir.path().join("describe.json"), other.to_string()).unwrap();
    let changed = deps(dir.path()).with_timeout_seconds(2);
    alice
        .node
        .update_config(|config| config.plugins = vec![changed])
        .unwrap();
    later(&alice, 300);
    let before = calls(dir.path());
    assert_eq!(alice.read_plugins().await, 1);
    // Described (and, the read having failed, described again), never read.
    let since = calls_since(dir.path(), before);
    assert!(
        !since.is_empty() && since.iter().all(|call| call == "describe"),
        "described, not run: {since:?}"
    );
    let read = read_of(&alice);
    assert_eq!(read.kept, Some(good), "the last good answer is kept");
    assert_eq!(read.last.unwrap().failure, Some(UnreadableReason::Failed));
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
async fn detaching_takes_the_kept_answer_away_and_attaching_again_reads_once_five_minutes_have_passed(
) {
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
    later(&alice, 300);
    assert_eq!(
        alice.read_plugins().await,
        1,
        "read once 5 minutes have passed"
    );
}

#[tokio::test]
async fn attaching_again_however_reads_no_sooner_than_five_minutes_after_the_last_read() {
    let (alice, dir) = attached().await;
    assert_eq!(alice.read_plugins().await, 1);
    later(&alice, 10);
    attach(&alice, json!({ "settings": { "repos": ["acme/app"] } })).await;
    assert_eq!(alice.read_plugins().await, 0, "made again as it was");
    attach(&alice, json!({ "settings": { "repos": ["acme/web"] } })).await;
    assert_eq!(
        alice.read_plugins().await,
        0,
        "made again with other settings"
    );
    let (status, _) = owner(&alice, Method::DELETE, ATTACHED, None).await;
    assert_eq!(status, 204);
    attach(&alice, json!({ "settings": { "repos": ["acme/app"] } })).await;
    assert_eq!(alice.read_plugins().await, 0, "taken away and made again");
    later(&alice, 289);
    assert_eq!(alice.read_plugins().await, 0, "299 seconds after the read");
    later(&alice, 1);
    assert_eq!(alice.read_plugins().await, 1, "300 seconds after the read");
    assert_eq!(reads(dir.path()), 2);
}

#[tokio::test]
async fn a_plugin_that_waits_for_its_timeout_holds_back_only_its_own_reads() {
    let (alice, dir) = attached().await;
    in_units(&alice, &["app", "web"]);
    let slow = tempfile::tempdir().unwrap();
    plugin_files(slow.path());
    set_mode(slow.path(), "slow");
    let lint = PluginConfig::command(
        id("lint"),
        "Lint",
        "Lint findings",
        deps(slow.path()).command.unwrap(),
    )
    .with_timeout_seconds(2);
    alice
        .node
        .update_config(|config| config.plugins.push(lint))
        .unwrap();
    alice.describe_plugins().await.unwrap();
    owner(&alice, Method::POST, "/api/plugins/lint/on", None).await;
    for unit in ["product", "app", "web"] {
        let body = json!({ "settings": { "repos": ["acme/app"] }, "everySeconds": 300 });
        let path = format!("/api/orgs/acme/units/{unit}/plugins/lint");
        let (status, made) = owner(&alice, Method::PUT, &path, Some(body)).await;
        assert_eq!(status, 200, "{made}");
    }

    assert_eq!(alice.start_due_plugin_reads(), 4);
    until("the quick plugin's read", || read_of(&alice).last.is_some()).await;
    later(&alice, 300);
    assert_eq!(
        alice.start_due_plugin_reads(),
        1,
        "the quick plugin's next read, and none of the slow plugin's still under way"
    );
    until("the quick plugin's next read", || reads(dir.path()) == 2).await;
    assert!(
        reads(slow.path()) < 3,
        "the quick plugin waited for the slow one"
    );
    let lint_of = |unit: &str| AttachmentOf {
        org: id("acme"),
        unit: id(unit),
        plugin: id("lint"),
    };
    until("the slow plugin's reads", || {
        ["product", "app", "web"]
            .iter()
            .all(|unit| reading(&alice.node, &lint_of(unit)).last.is_some())
    })
    .await;
    assert_eq!(reads(slow.path()), 3, "each slow read once");
}

#[tokio::test]
async fn a_read_describes_the_plugin_at_most_once() {
    let (alice, dir) = attached().await;
    alice.read_plugins().await;
    // The entry changes, so the read describes the plugin first, and that describe speaks another exchange.
    let other = json!({ "plugins": ["other/1"], "settings": [], "rules": [] });
    std::fs::write(dir.path().join("describe.json"), other.to_string()).unwrap();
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
        "described once, not run"
    );
    assert_eq!(
        read_of(&alice).last.unwrap().failure,
        Some(UnreadableReason::Failed)
    );
    // It speaks agency-plugin/1 again and its read fails: described before the read, and not again after it.
    std::fs::write(
        dir.path().join("describe.json"),
        described(true).to_string(),
    )
    .unwrap();
    set_mode(dir.path(), "fail");
    later(&alice, 300);
    let before = calls(dir.path());
    assert_eq!(alice.read_plugins().await, 1);
    assert_eq!(calls_since(dir.path(), before), ["describe", "read"]);
}

#[tokio::test]
async fn a_plugin_whose_describe_fails_is_described_once_in_five_minutes_however_attached() {
    let (alice, dir) = attached().await;
    alice.read_plugins().await;
    let other = json!({ "plugins": ["other/1"], "settings": [], "rules": [] });
    std::fs::write(dir.path().join("describe.json"), other.to_string()).unwrap();
    let changed = deps(dir.path()).with_timeout_seconds(2);
    alice
        .node
        .update_config(|config| config.plugins = vec![changed])
        .unwrap();
    later(&alice, 300);
    let before = calls(dir.path());
    assert_eq!(alice.read_plugins().await, 1);
    // With no describe, an attachment with no settings and no limits is taken.
    let bare = json!({ "everySeconds": 300 });
    for _ in 0..29 {
        later(&alice, 10);
        let (status, made) = owner(&alice, Method::PUT, ATTACHED, Some(bare.clone())).await;
        assert_eq!(status, 200, "{made}");
        assert_eq!(
            alice.read_plugins().await,
            0,
            "within 5 minutes of the describe"
        );
    }
    later(&alice, 10);
    assert_eq!(
        alice.read_plugins().await,
        1,
        "5 minutes after the describe"
    );
    assert_eq!(calls_since(dir.path(), before), ["describe", "describe"]);
}

#[tokio::test]
async fn a_read_whose_answer_cannot_be_kept_still_holds_back_the_next() {
    let (alice, dir) = attached().await;
    // The kept answers' directory is a file, so the answer cannot be written.
    let answers = alice.data_dir().join("plugin-answers");
    assert!(!answers.exists());
    std::fs::write(&answers, "").unwrap();
    assert_eq!(alice.start_due_plugin_reads(), 1);
    let log = alice.data_dir().join("logs/node.jsonl");
    until("the read's failure in the log", || {
        std::fs::read_to_string(&log)
            .unwrap_or_default()
            .contains("a plugin read could not be kept")
    })
    .await;
    later(&alice, 10);
    assert_eq!(alice.start_due_plugin_reads(), 0, "the next tick");
    later(&alice, 290);
    assert_eq!(
        alice.start_due_plugin_reads(),
        1,
        "5 minutes after the read"
    );
    until("the second read", || reads(dir.path()) == 2).await;
}

#[tokio::test]
async fn the_answer_of_a_read_whose_attachment_was_made_again_meanwhile_is_not_kept() {
    let (alice, dir) = with_plugin(|dir| deps(dir).with_timeout_seconds(5)).await;
    set_mode(dir.path(), "late");
    attach(&alice, json!({ "settings": { "repos": ["acme/app"] } })).await;
    assert_eq!(alice.start_due_plugin_reads(), 1);
    until("the read", || reads(dir.path()) == 1).await;
    attach(&alice, json!({ "settings": { "repos": ["acme/web"] } })).await;
    until("the answer", || {
        calls_since(dir.path(), 0).contains(&"answered".to_owned())
    })
    .await;
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    assert_eq!(
        read_of(&alice),
        Reading {
            kept: None,
            last: None
        },
        "an answer of the settings before"
    );
    assert_eq!(alice.read_plugins().await, 0, "the read ran the plugin");
    later(&alice, 300);
    set_mode(dir.path(), "ok");
    assert_eq!(alice.read_plugins().await, 1);
    let request = std::fs::read_to_string(dir.path().join("request")).unwrap();
    assert!(request.contains("acme/web"), "{request}");
    assert!(read_of(&alice).kept.is_some());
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

/// Every file under `dir` but those under `skipped`.
fn files_outside(dir: &Path, skipped: &Path) -> Vec<std::path::PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return vec![];
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| !path.starts_with(skipped))
        .flat_map(|path| {
            if path.is_dir() {
                files_outside(&path, skipped)
            } else {
                vec![path]
            }
        })
        .collect()
}

/// The files under `dir` but `skipped` that hold `marker`.
fn holding(dir: &Path, skipped: &Path, marker: &str) -> Vec<std::path::PathBuf> {
    files_outside(dir, skipped)
        .into_iter()
        .filter(|file| {
            std::fs::read(file)
                .is_ok_and(|bytes| bytes.windows(marker.len()).any(|w| w == marker.as_bytes()))
        })
        .collect()
}

#[tokio::test]
async fn what_a_plugin_answers_is_in_no_log_error_status_push_notice_or_federation() {
    const MARKERS: [&str; 3] = ["businessmarker", "titlemarker", "731904266"];
    // Bob joins before the org moves to units, which a member's node does not take yet: he reads the team through
    // federation all the same.
    let (alice, _) = with_guest().await;
    let bob = joined_bob(&alice).await;
    let dir = plugin_on(&alice, deps).await;
    attach(&alice, json!({ "settings": { "repos": ["acme/app"] } })).await;
    let business = json!({
        "parts": [{ "type": "text", "title": "titlemarker", "text": "businessmarker" }],
        "measures": [{ "id": "critical", "value": "731904266" }]
    });
    std::fs::write(dir.path().join("answer.json"), business.to_string()).unwrap();
    assert_eq!(alice.read_plugins().await, 1);
    let kept = serde_json::to_string(&read_of(&alice).kept.unwrap()).unwrap();
    for marker in MARKERS {
        assert!(kept.contains(marker), "{marker} was read: {kept}");
    }
    // A read that fails, with the business data in what the node refuses (a mock part), and one past its time.
    let refused = json!({
        "parts": [{ "type": "mock", "title": "titlemarker", "html": "<p>businessmarker</p>", "fallback": "731904266" }],
        "measures": []
    });
    std::fs::write(dir.path().join("answer.json"), refused.to_string()).unwrap();
    later(&alice, 300);
    assert_eq!(alice.read_plugins().await, 1);
    set_mode(dir.path(), "slow");
    later(&alice, 300);
    assert_eq!(alice.read_plugins().await, 1);
    // The member's node reads the team through federation, and each federation read is made as the member.
    refresh(&bob.node).await.unwrap();
    let mut federated = String::new();
    for path in [
        "/fed/v1/orgs/acme/about",
        "/fed/v1/orgs/acme/funding",
        "/fed/v1/orgs/acme/versions",
        "/fed/v1/teams/acme/app/view",
        "/fed/v1/teams/acme/app/usage",
        "/fed/v1/teams/acme/app/activity",
        "/fed/v1/teams/acme/app/evaluation",
        "/fed/v1/teams/acme/app/effort",
        "/fed/v1/teams/acme/app/tickets",
    ] {
        later(&alice, 1);
        let auth = sign_read(bob.node.key(), &id("bob"), "GET", path, alice.node.now());
        let mut request = reqwest::Client::new().get(format!("{}{path}", alice.url()));
        for (name, value) in agency_adapters::peers::read_headers(&auth) {
            request = request.header(name, value);
        }
        let response = request.send().await.unwrap();
        let status = response.status();
        federated.push_str(&format!(
            "{path} {status}: {}\n",
            response.text().await.unwrap()
        ));
    }
    assert!(
        federated.contains("/fed/v1/teams/acme/app/view 200 OK"),
        "{federated}"
    );
    let status = common::agency_in(&alice.data_dir())
        .arg("status")
        .output()
        .unwrap();
    assert!(status.status.success(), "{status:?}");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&status.stdout),
        String::from_utf8_lossy(&status.stderr)
    );
    let (_, list) = owner(&alice, Method::GET, "/api/plugins", None).await;
    let notified = format!("{:?}", alice.notifier.0.lock().unwrap());
    let answers = alice.data_dir().join("plugin-answers");
    for marker in MARKERS {
        assert!(
            !said.contains(marker),
            "agency status says {marker}: {said}"
        );
        assert!(
            !list.to_string().contains(marker),
            "the list holds {marker}: {list}"
        );
        assert!(
            !notified.contains(marker),
            "a notice holds {marker}: {notified}"
        );
        assert!(
            !federated.contains(marker),
            "a federation read gives {marker}: {federated}"
        );
        let found = holding(&alice.data_dir(), &answers, marker);
        assert!(
            found.is_empty(),
            "{marker} is kept outside the answers, logs included: {found:?}"
        );
        let found = holding(&bob.data_dir(), &answers, marker);
        assert!(
            found.is_empty(),
            "{marker} reached the member's node: {found:?}"
        );
    }
}
