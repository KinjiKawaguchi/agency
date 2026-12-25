//! The plugin "development numbers" on a node ("Development numbers" of "The plugins built into the node" in
//! docs/protocol.md): the numbers of a unit's teams are the node's own evaluation, a team on another node is named
//! and not read, a team whose runtime reports no usage has no cost, and a read of the plugin never makes the
//! evaluation read the delivery service sooner than its cache would (L1), nor drops a fetch half done when the call
//! is cancelled (L2).
mod common;

use agency_core::plugins::development::numbers_of;
use agency_core::ports::{NotRead, TeamReading};
use common::evaluation::{configure, facts};
use common::plugins::in_units;
use common::put_org_in_units;
use common::{alice_on, id, memory_runtime, node_reading_through_the_cache, Running};
use std::time::Duration;

/// Alice's node reads GitHub through the cache the real node has; her org `acme` is in units, with `app` a team that
/// runs here and `web` a team that runs on another node.
async fn running() -> Running {
    let (runtime, memory) = memory_runtime();
    let node = node_reading_through_the_cache("alice", runtime).await;
    let alice = alice_on(node, &memory);
    configure(&alice);
    alice.delivery.0.lock().unwrap().facts = Some(Ok(facts()));
    in_units(&alice, &["app"]);
    alice
}

fn asked(alice: &Running) -> usize {
    alice.delivery.0.lock().unwrap().asked.len()
}

#[tokio::test]
async fn the_numbers_of_a_unit_are_the_evaluations_for_the_last_seven_days() {
    let alice = running().await;
    let teams = numbers_of(&alice.node, &id("acme"), &id("product"))
        .await
        .unwrap();
    assert_eq!(teams.len(), 1);
    assert_eq!(teams[0].team, id("app"));
    let TeamReading::Read(numbers) = &teams[0].reading else {
        panic!("not read: {:?}", teams[0].reading);
    };
    assert_eq!(numbers.merges, 1);
    assert_eq!(numbers.median_seconds_to_ship, Some(3600));
    assert_eq!(
        numbers.cost_per_item_usd, None,
        "the runtime reports no usage, which is not a cost of 0"
    );
}

#[tokio::test]
async fn a_unit_the_definition_does_not_name_is_unknown() {
    let alice = running().await;
    assert!(numbers_of(&alice.node, &id("acme"), &id("nowhere"))
        .await
        .is_err());
}

#[tokio::test]
async fn a_team_with_no_repository_is_not_read_and_the_source_is_not_asked() {
    let (runtime, memory) = memory_runtime();
    let alice = alice_on(
        node_reading_through_the_cache("alice", runtime).await,
        &memory,
    );
    in_units(&alice, &["app"]);
    let teams = numbers_of(&alice.node, &id("acme"), &id("app"))
        .await
        .unwrap();
    assert_eq!(
        teams[0].reading,
        TeamReading::NotRead(NotRead::NoRepositories)
    );
    assert_eq!(asked(&alice), 0);
}

#[tokio::test]
async fn a_team_whose_delivery_cannot_be_read_is_not_read_and_says_so_in_its_own_words() {
    let alice = running().await;
    alice.delivery.0.lock().unwrap().facts = Some(Err("secret words of GitHub".into()));
    let teams = numbers_of(&alice.node, &id("acme"), &id("app"))
        .await
        .unwrap();
    assert_eq!(
        teams[0].reading,
        TeamReading::NotRead(NotRead::NotAvailable)
    );
    assert!(
        !format!("{teams:?}").contains("secret"),
        "what the source said is never passed on"
    );
}

/// L1: any number of reads, in a window of the cache, make one call to the service; and the evaluation of its default
/// 14 days, asked after them, makes none: the plugin asks from the start of that period, which holds its 7 days.
#[tokio::test]
async fn many_reads_in_a_cache_window_make_one_call_and_the_evaluation_after_them_none() {
    let alice = running().await;
    for _ in 0..5 {
        numbers_of(&alice.node, &id("acme"), &id("app"))
            .await
            .unwrap();
    }
    assert_eq!(asked(&alice), 1, "five reads, one call to the service");
    agency_core::evaluation::org_evaluation(&alice.node, &id("acme"), None)
        .await
        .unwrap();
    assert_eq!(
        asked(&alice),
        1,
        "the evaluation is served from what was read"
    );
}

/// L2: a call cancelled while the service is being read leaves the fetch going and the cache written: the next read
/// is served from it and asks the service no more.
#[tokio::test]
async fn a_cancelled_call_leaves_the_fetch_and_the_cache_write_complete() {
    let alice = running().await;
    alice.delivery.0.lock().unwrap().delay = Duration::from_millis(400);
    let cancelled = tokio::time::timeout(
        Duration::from_millis(50),
        numbers_of(&alice.node, &id("acme"), &id("app")),
    )
    .await;
    assert!(cancelled.is_err(), "the read was cut off while it waited");
    tokio::time::sleep(Duration::from_millis(900)).await;
    alice.delivery.0.lock().unwrap().delay = Duration::ZERO;
    let teams = numbers_of(&alice.node, &id("acme"), &id("app"))
        .await
        .unwrap();
    assert!(matches!(teams[0].reading, TeamReading::Read(_)));
    assert_eq!(asked(&alice), 1, "the cut-off fetch finished and was kept");
}

#[tokio::test]
async fn a_team_that_runs_on_another_node_is_named_and_not_read() {
    let alice = running().await;
    put_org_in_units(
        &alice,
        serde_json::json!([
            { "id": "product", "label": "Product", "head": "alice" },
            { "id": "app", "label": "app", "parent": "product", "team": { "node": alice.url() } },
            { "id": "web", "label": "web", "parent": "product", "team": { "node": "http://127.0.0.1:1" } }
        ]),
        serde_json::json!([]),
        &[("alice", "product")],
        "product",
    );
    let teams = numbers_of(&alice.node, &id("acme"), &id("product"))
        .await
        .unwrap();
    let found: Vec<_> = teams.iter().map(|team| team.team.to_string()).collect();
    assert_eq!(found, ["app", "web"]);
    assert!(matches!(teams[0].reading, TeamReading::Read(_)));
    assert_eq!(teams[1].reading, TeamReading::OnAnotherNode);
    assert_eq!(asked(&alice), 1, "only the team that runs here is read");
}

#[tokio::test]
async fn the_node_lists_the_plugin_as_its_own_with_its_rules_when_the_owner_names_it() {
    use agency_core::config::PluginConfig;
    use agency_proto::plugin::Provider;
    let alice = running().await;
    alice
        .node
        .update_config(|config| {
            let mut list = config.plugins().to_vec();
            list.push(PluginConfig::built_in(id("agency-development-numbers")));
            *config = config.clone().with_plugins(list)
        })
        .unwrap();
    alice.describe_plugins().await.unwrap();
    let list = agency_core::plugins::list(&alice.node, &|_| true).unwrap();
    let listed = &list.plugins[0];
    assert_eq!(listed.id, id("agency-development-numbers"));
    assert_eq!(listed.provider, Provider::Node);
    assert_eq!(listed.keys.as_ref().unwrap().len(), 0);
    let rules: Vec<_> = listed
        .rules
        .iter()
        .map(|rule| rule.id.to_string())
        .collect();
    assert_eq!(rules, ["merges-at-least", "ship-time-at-most"]);
}
