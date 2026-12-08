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
    let input = json!({ "token": token, "environment": "sandbox", "label": "iPhone", "events": events });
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
async fn a_broken_rule_is_told_once_to_the_tokens_that_name_rule_naming_the_unit_and_not_the_rule() {
    let (alice, _dir) = told_of_rules().await;
    alice.read_plugins().await;
    assert_eq!(notify_step(&alice)["step"], "claimed", "claimed by the read");
    assert!(rules_sent(&alice).is_empty(), "told by the push check, not the read");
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
async fn an_attachment_that_names_request_is_refused_when_the_teams_runtime_does_not_list_ask_and_close() {
    let (alice, _dir) = with_plugin(deps).await;
    let body = json!({ "settings": { "repos": ["acme/app"] }, "onBroken": ["mark", "request"] });
    let (status, answer) = owner(&alice, Method::PUT, ATTACHED, Some(body)).await;
    assert_eq!(status, 400, "{answer}");
    assert!(answer.to_string().contains("onBroken request"), "{answer}");
    let body = json!({ "settings": { "repos": ["acme/app"] }, "onBroken": ["mark", "notify"] });
    let (status, answer) = owner(&alice, Method::PUT, ATTACHED, Some(body)).await;
    assert_eq!(status, 200, "{answer}");
}
