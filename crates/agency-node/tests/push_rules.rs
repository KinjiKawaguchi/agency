//! A broken rule's `notify` ("When a rule breaks" in docs/protocol.md; agency#3449): a read that finds a rule of an
//! attachment naming `notify` broken claims the notice, and the next push check tells it once, as the kind `rule`, to
//! every token that names `rule`, naming the unit and never the rule. Once its key is recorded, the notice counts as
//! taken; another read while the breaking stays open tells nothing again. An attachment that names `request` is refused
//! where the requests could not go.
mod common;

use agency_core::notice::{Notice, NoticeKind};
use agency_core::push::notify_waiting;
use common::plugin_reads::*;
use common::plugins::owner;
use common::Running;
use reqwest::Method;
use serde_json::{json, Value};

const TOKEN_A: &str = "ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12";
const TOKEN_B: &str = "cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34";

async fn register(running: &Running, token: &str, events: Value) {
    let input =
        json!({ "token": token, "environment": "sandbox", "label": "iPhone", "events": events });
    let (status, answer) = owner(running, Method::POST, "/api/push/tokens", Some(input)).await;
    assert_eq!(status, 200, "{answer}");
}

fn rules_sent(running: &Running) -> Vec<(String, Notice)> {
    running
        .notifier
        .0
        .lock()
        .unwrap()
        .sent
        .iter()
        .filter(|(_, notice)| matches!(notice.kind, NoticeKind::Rule { .. }))
        .cloned()
        .collect()
}

fn notify_step(alice: &Running) -> Value {
    let text = std::fs::read_to_string(alice.data_dir().join("rule-breakings.json")).unwrap();
    let record: Value = serde_json::from_str(&text).unwrap();
    record["open"][0]["notify"].clone()
}

/// `deps` attached to `app` naming `notify`, a token for `rule` and one for requests only, and one push check that
/// has seen the node's state, so that what follows is news.
async fn told_of_rules() -> (Running, tempfile::TempDir) {
    let (alice, dir) = with_plugin(deps).await;
    attach(
        &alice,
        json!({ "settings": { "repos": ["acme/app"] }, "onBroken": ["notify"] }),
    )
    .await;
    register(&alice, TOKEN_A, json!(["rule"])).await;
    register(&alice, TOKEN_B, json!(["request"])).await;
    notify_waiting(&alice.node).await.unwrap();
    (alice, dir)
}

#[tokio::test]
async fn a_broken_rule_is_told_once_to_the_tokens_that_name_rule_naming_the_unit_and_not_the_rule()
{
    let (alice, _dir) = told_of_rules().await;
    alice.read_plugins().await;
    assert_eq!(
        notify_step(&alice)["step"],
        "claimed",
        "claimed by the read"
    );
    assert!(
        rules_sent(&alice).is_empty(),
        "told by the push check, not the read"
    );
    notify_waiting(&alice.node).await.unwrap();
    let sent = rules_sent(&alice);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].0, TOKEN_A);
    let NoticeKind::Rule {
        org, unit, plugin, ..
    } = &sent[0].1.kind
    else {
        panic!("{sent:?}");
    };
    assert_eq!(
        (org.as_str(), unit.as_str(), plugin.as_str()),
        ("acme", "app", "deps")
    );
    assert_eq!(notify_step(&alice), json!({ "step": "done" }));
    // Still broken: neither the next read nor the next check tells it again.
    later(&alice, 300);
    alice.read_plugins().await;
    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(rules_sent(&alice).len(), 1);
}

#[tokio::test]
async fn an_attachment_that_names_only_mark_tells_nothing() {
    let (alice, _dir) = with_plugin(deps).await;
    attach(
        &alice,
        json!({ "settings": { "repos": ["acme/app"] }, "onBroken": ["mark"] }),
    )
    .await;
    register(&alice, TOKEN_A, json!(["rule"])).await;
    notify_waiting(&alice.node).await.unwrap();
    alice.read_plugins().await;
    notify_waiting(&alice.node).await.unwrap();
    assert!(rules_sent(&alice).is_empty());
}

#[tokio::test]
async fn an_attachment_that_names_request_is_refused_when_the_teams_runtime_does_not_list_ask_and_close(
) {
    let (alice, _dir) = with_plugin(deps).await;
    let body = json!({ "settings": { "repos": ["acme/app"] }, "onBroken": ["mark", "request"] });
    let (status, answer) = owner(&alice, Method::PUT, ATTACHED, Some(body)).await;
    assert_eq!(status, 400, "{answer}");
    assert!(answer.to_string().contains("onBroken request"), "{answer}");
    let body = json!({ "settings": { "repos": ["acme/app"] }, "onBroken": ["mark", "notify"] });
    let (status, answer) = owner(&alice, Method::PUT, ATTACHED, Some(body)).await;
    assert_eq!(status, 200, "{answer}");
}

/// A rule's notice that a destination failed to take is sent to it again on a later pass while the rule stays broken,
/// as a request's is: the notice is settled once its key is recorded, but a failed destination keeps its retry.
#[tokio::test]
async fn a_rule_notice_that_failed_is_tried_again_while_the_rule_stays_broken() {
    let (alice, _dir) = told_of_rules().await;
    alice.read_plugins().await;
    alice.notifier.0.lock().unwrap().failing = true;
    let failed = notify_waiting(&alice.node).await.unwrap();
    assert_eq!(
        (failed.sent, failed.failures.len()),
        (0, 1),
        "the token that names rule fails"
    );
    alice.notifier.0.lock().unwrap().failing = false;
    let retried = notify_waiting(&alice.node).await.unwrap();
    assert_eq!(
        retried.sent, 1,
        "the failed notice is tried again on the next pass"
    );
}

/// The collapse id goes to the push service beside a payload that names the org, the unit and the plugin: it must not
/// let the rule be read back by trying the names a plugin's rules could have.
#[test]
fn the_collapse_id_does_not_give_the_rule_away() {
    let id = |text: &str| agency_proto::Id::parse(text).unwrap();
    let notice = Notice {
        kind: NoticeKind::Rule {
            org: id("acme"),
            unit: id("app"),
            plugin: id("deps"),
            rule: id("critical"),
            label: None,
        },
        badge: 0,
    };
    let collapse = notice.collapse_id();
    let guesses = ["outdated", "license", "critical", "secrets", "stale"];
    let found = guesses.iter().find(|guess| {
        agency_proto::digest::sha256_hex(format!("rule/acme/app/deps/{guess}").as_bytes())[..32]
            == collapse
    });
    assert_eq!(
        found, None,
        "the rule is read back from the collapse id and the payload's org, unit and plugin"
    );
}

/// A failed destination's retry ends with its breaking: once the rule is kept again, the notice is not sent again.
#[tokio::test]
async fn a_failed_rule_notice_is_not_sent_again_once_its_rule_is_kept_again() {
    let (alice, dir) = told_of_rules().await;
    alice.read_plugins().await;
    alice.notifier.0.lock().unwrap().failing = true;
    let failed = notify_waiting(&alice.node).await.unwrap();
    assert_eq!(failed.failures.len(), 1, "the token that names rule fails");
    let kept = json!({ "parts": [{ "type": "text", "text": "0 critical" }], "measures": [{ "id": "critical", "value": "0" }] });
    std::fs::write(dir.path().join("answer.json"), kept.to_string()).unwrap();
    later(&alice, 300);
    alice.read_plugins().await;
    alice.notifier.0.lock().unwrap().failing = false;
    let after = notify_waiting(&alice.node).await.unwrap();
    assert_eq!(after.sent, 0, "the breaking ended");
}

/// A breaking's notice is news only while its `notify` is claimed: one that still waits (a bound had no room) is told
/// nothing, and one that was told is not told again even once its key is no longer in the notified list.
#[tokio::test]
async fn only_a_claimed_notice_is_news() {
    let (alice, _dir) = told_of_rules().await;
    alice.read_plugins().await;
    let path = alice.data_dir().join("rule-breakings.json");
    let mut record: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let claimed = record["open"][0]["notify"].clone();
    assert_eq!(claimed["step"], "claimed", "{record}");
    record["open"][0]["notify"] = json!({ "step": "waiting" });
    std::fs::write(&path, record.to_string()).unwrap();
    notify_waiting(&alice.node).await.unwrap();
    assert!(rules_sent(&alice).is_empty(), "a notice that waits");
    record["open"][0]["notify"] = json!({ "step": "done" });
    std::fs::write(&path, record.to_string()).unwrap();
    let notified = alice.data_dir().join("notified.json");
    let keys: Vec<String> =
        serde_json::from_str(&std::fs::read_to_string(&notified).unwrap()).unwrap();
    let others: Vec<String> = keys
        .into_iter()
        .filter(|key| !key.starts_with("rule/"))
        .collect();
    std::fs::write(&notified, serde_json::to_string(&others).unwrap()).unwrap();
    notify_waiting(&alice.node).await.unwrap();
    assert!(rules_sent(&alice).is_empty(), "a notice that was told");
    // The same record with the notice claimed again is read and told: the absences above are of a record that is read.
    record["open"][0]["notify"] = claimed;
    std::fs::write(&path, record.to_string()).unwrap();
    notify_waiting(&alice.node).await.unwrap();
    assert_eq!(rules_sent(&alice).len(), 1, "a claimed notice");
}

/// The notice carries the unit's label from the definition, and none when the node hides titles.
#[tokio::test]
async fn a_rule_notice_carries_the_units_label_unless_titles_are_hidden() {
    for is_hidden in [false, true] {
        let (alice, _dir) = told_of_rules().await;
        alice
            .node
            .update_config(|config| config.hide_titles = is_hidden)
            .unwrap();
        alice.read_plugins().await;
        notify_waiting(&alice.node).await.unwrap();
        let sent = rules_sent(&alice);
        let NoticeKind::Rule { label, .. } = &sent.first().expect("told").1.kind else {
            panic!("{sent:?}");
        };
        assert_eq!(label.is_none(), is_hidden, "{label:?}");
    }
}
