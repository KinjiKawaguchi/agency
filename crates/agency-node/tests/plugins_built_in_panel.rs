//! A plugin built into the node, switched on and attached to a unit as any plugin is: its panel carries the node's own
//! name and line on what it reads (its entry has none), and the parts its read gave.
mod common;

use agency_core::config::{PluginConfig, PluginKeyConfig};
use agency_core::plugins::{attach, switch, unit_plugins};
use agency_proto::explanation::Part;
use agency_proto::plugin::{Language, PluginAttachInput};
use common::access::behind_access_with_built_ins;
use common::built_in_fake::Fake;
use common::id;
use common::plugins::in_units;
use common::plugins::owner;
use reqwest::Method;
use std::sync::Arc;

#[tokio::test]
async fn the_panel_of_a_built_in_plugin_has_the_nodes_words_and_what_it_read() {
    let alice = behind_access_with_built_ins((
        vec![Arc::new(Fake)],
        Arc::new(|_| Some("a-key-long-enough".to_owned())),
    ))
    .await;
    in_units(&alice, &["app"]);
    let entry = PluginConfig::built_in(id("agency-fake"))
        .with_keys(vec![PluginKeyConfig::new("Token", "FAKE_TOKEN")]);
    alice
        .node
        .update_config(|config| *config = config.clone().with_plugins(vec![entry]))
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
    attach(
        &alice.node,
        &id("acme"),
        &id("app"),
        &id("agency-fake"),
        input,
    )
    .await
    .unwrap();
    assert_eq!(alice.read_plugins().await, 1);

    let panel_in = |language| {
        let panels = unit_plugins(&alice.node, &id("acme"), &id("app"), language)
            .unwrap()
            .panels;
        assert_eq!(panels.len(), 1);
        panels.into_iter().next().unwrap()
    };
    let english = panel_in(Language::English);
    assert_eq!(english.label, "The node's fake");
    assert_eq!(english.reads, "Nothing, in the node's own words");
    assert_eq!(text_of(&english), "hello");
    // The same read serves the other language, with nothing else changed.
    let japanese = panel_in(Language::Japanese);
    assert_eq!(text_of(&japanese), "こんにちは");
    assert_eq!(
        (japanese.label, japanese.read_at, japanese.rules),
        (english.label, english.read_at, english.rules)
    );
}

fn text_of(panel: &agency_proto::plugin::Panel) -> String {
    let Some(Part::Text { text, .. }) = panel.parts.as_ref().and_then(|parts| parts.first()) else {
        panic!("a text part");
    };
    text.clone()
}

#[tokio::test]
async fn the_unit_read_takes_the_language_from_lang_and_gives_english_for_any_other_word() {
    let alice = behind_access_with_built_ins((
        vec![Arc::new(Fake)],
        Arc::new(|_| Some("a-key-long-enough".to_owned())),
    ))
    .await;
    in_units(&alice, &["app"]);
    let entry = PluginConfig::built_in(id("agency-fake"))
        .with_keys(vec![PluginKeyConfig::new("Token", "FAKE_TOKEN")]);
    alice
        .node
        .update_config(|config| *config = config.clone().with_plugins(vec![entry]))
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
    attach(
        &alice.node,
        &id("acme"),
        &id("app"),
        &id("agency-fake"),
        input,
    )
    .await
    .unwrap();
    assert_eq!(alice.read_plugins().await, 1);
    let path = "/api/orgs/acme/units/app/plugins";
    for (query, expected) in [
        ("", "hello"),
        ("?lang=en", "hello"),
        ("?lang=ja", "こんにちは"),
        ("?lang=fr", "hello"),
        ("?lang=JA", "hello"),
    ] {
        let (status, body) = owner(&alice, Method::GET, &format!("{path}{query}"), None).await;
        assert_eq!(status, 200, "{query}: {body}");
        assert_eq!(body["panels"][0]["parts"][0]["text"], expected, "{query}");
    }
}
