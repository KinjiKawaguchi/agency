//! The maintenance plugin built into the node, entered in `config.json` with its key and its repositories, attached to a
//! unit, and read against a fake GitHub: the panel draws the table, the rules are evaluated on its measures and name the
//! repositories that break them, and the owner's token is in the one header of the calls to GitHub.
mod common;

use agency_adapters::built_in_http::Origin;
use agency_adapters::built_in_plugins::Maintenance;
use agency_core::config::{PluginConfig, PluginKeyConfig};
use agency_core::plugins::{attach, switch, unit_plugins};
use agency_proto::explanation::Part;
use agency_proto::plugin::{Language, PluginAttachInput, RuleState, SettingValue};
use axum::http::{HeaderMap, Uri};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use common::plugins::in_units;
use common::{id, memory_runtime, node_with_built_ins};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const TOKEN: &str = "ghp_the_owners_token";

/// A GitHub with `acme/app` (a critical alert, a week-old update) and `acme/web` (nothing open), which notes the
/// `Authorization` headers it was given.
async fn github() -> (u16, Arc<Mutex<Vec<Option<String>>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let noted = Arc::clone(&seen);
    let app = Router::new().fallback(get(move |headers: HeaderMap, uri: Uri| {
        let noted = Arc::clone(&noted);
        async move {
            let header = headers.get("authorization").map(|v| v.to_str().unwrap().to_owned());
            noted.lock().unwrap().push(header);
            let is_app = uri.path().starts_with("/repos/acme/app/");
            let body = match (is_app, uri.path().ends_with("/alerts")) {
                (true, true) => json!([{ "security_advisory": { "severity": "critical" } }]),
                (true, false) => json!([{ "user": { "login": "renovate[bot]" }, "created_at": "2020-01-01T00:00:00Z" }]),
                (false, _) => json!([]),
            };
            body.to_string().into_response()
        }
    }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (port, seen)
}

#[tokio::test]
async fn the_panel_draws_its_table_and_the_rules_name_the_repository_that_breaks_them() {
    let (port, seen) = github().await;
    let (runtime, _) = memory_runtime();
    let maintenance = Maintenance::reading(Origin::loopback_for_tests(port));
    let alice = node_with_built_ins(
        "alice",
        runtime,
        vec![Arc::new(maintenance)],
        Arc::new(|variable| (variable == "GITHUB_TOKEN").then(|| TOKEN.to_owned())),
    )
    .await;
    agency_core::orgs::create(&alice.node, id("acme"), "Acme".into()).unwrap();
    in_units(&alice, &["app"]);
    let repos = vec!["acme/app".to_owned(), "acme/web".to_owned()];
    let entry = PluginConfig::built_in(id("agency-maintenance"))
        .with_keys(vec![PluginKeyConfig::new("GitHub token", "GITHUB_TOKEN")])
        .with_settings(BTreeMap::from([(
            "repos".to_owned(),
            SettingValue::Lines(repos),
        )]));
    alice
        .node
        .update_config(|config| *config = config.clone().with_plugins(vec![entry]))
        .unwrap();
    alice.describe_plugins().await.unwrap();
    switch(&alice.node, &id("agency-maintenance"), true, &|_| true)
        .await
        .unwrap();
    let input = PluginAttachInput {
        settings: None,
        limits: None,
        on_broken: None,
        every_seconds: Some(300),
    };
    attach(
        &alice.node,
        &id("acme"),
        &id("app"),
        &id("agency-maintenance"),
        input,
    )
    .await
    .unwrap();
    assert_eq!(alice.read_plugins().await, 1);

    let panels = unit_plugins(&alice.node, &id("acme"), &id("app"), Language::English)
        .unwrap()
        .panels;
    assert_eq!(panels[0].label, "Maintenance state");
    let Some(Part::Table { rows, .. }) = panels[0].parts.as_ref().and_then(|parts| parts.first())
    else {
        panic!("no table: {:?}", panels[0].parts);
    };
    assert_eq!(rows[0][0], "acme/app");
    assert_eq!(rows[1], ["acme/web", "0", "0", "0", "0", "0"]);
    let rule = |name: &str| {
        panels[0]
            .rules
            .iter()
            .find(|rule| rule.rule.as_str() == name)
            .unwrap()
    };
    assert_eq!(rule("no-urgent-alerts").state, RuleState::Broken);
    assert_eq!(rule("no-old-update").state, RuleState::Broken);
    let beyond = rule("no-urgent-alerts").beyond.as_ref().unwrap();
    assert_eq!(
        beyond.items.iter().map(String::as_str).collect::<Vec<_>>(),
        ["acme/app"]
    );
    let ja = unit_plugins(&alice.node, &id("acme"), &id("app"), Language::Japanese)
        .unwrap()
        .panels;
    let Some(Part::Table {
        title,
        rows: ja_rows,
        ..
    }) = ja[0].parts.as_ref().and_then(|parts| parts.first())
    else {
        panic!("no table in Japanese");
    };
    assert_eq!(title.as_deref(), Some("保守の状態"));
    assert_eq!(ja_rows[1], ["acme/web", "0", "0", "0", "0", "0"]);
    assert_eq!(
        ja[0].rules.len(),
        panels[0].rules.len(),
        "the rules are the same"
    );
    let headers = seen.lock().unwrap();
    assert_eq!(headers.len(), 4, "two lists of each repository");
    assert!(headers
        .iter()
        .all(|one| one.as_deref() == Some(&format!("Bearer {TOKEN}")[..])));
}
