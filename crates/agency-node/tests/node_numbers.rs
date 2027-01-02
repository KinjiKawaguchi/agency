//! The plugin "node numbers" on a node ("Node numbers" of "The plugins built into the node" in docs/protocol.md): it
//! reads the funding readings the node keeps and nothing of any unit, gives them to a top unit alone, and a KPI linked
//! to its output takes the finished days. All figures here are made up.
mod common;

use agency_core::config::{FundingConfig, PluginConfig, UsageCollector};
use agency_core::plugins::node_numbers::weekly_limit;
use agency_core::ports::{LimitDay, WeeklyLimit};
use agency_proto::client::FundingKind;
use agency_proto::clock::{self, Duration};
use agency_proto::observation::Source;
use agency_proto::org::OrgDefinition;
use agency_proto::Date;
use common::guests::with_guest;
use common::plugins::{in_units, owner};
use common::{id, Running};
use reqwest::Method;
use serde_json::{json, Value};

/// A node whose one funding source read 30 percent yesterday and 50 now, under a top unit `product` with `app` below.
async fn running() -> Running {
    let (alice, _) = with_guest().await;
    in_units(&alice, &["app"]);
    let source = FundingConfig {
        id: id("a"),
        label: "a".into(),
        kind: FundingKind::Subscription,
        usage_file: None,
        collector: Some(UsageCollector::Claude {
            config_dir: None,
            session_config_dir: None,
            renew: false,
            command: None,
        }),
        seven_day_threshold: None,
    };
    alice
        .node
        .update_config(|config| config.funding = vec![source])
        .unwrap();
    let now = alice.node.now();
    let ends = clock::format(now + Duration::days(3));
    let lines: Vec<String> = [(24, 30), (0, 50)]
        .into_iter()
        .map(|(hours_ago, used)| {
            let at = clock::format(now - Duration::hours(hours_ago));
            format!(r#"{{"at":"{at}","sevenDay":{used},"resetsAt":"{ends}"}}"#)
        })
        .collect();
    let usage = alice.data_dir().join("usage");
    std::fs::create_dir_all(&usage).unwrap();
    std::fs::write(usage.join("a.readings"), lines.join("\n")).unwrap();
    alice
}

fn yesterday() -> LimitDay {
    LimitDay {
        date: Date::parse("2026-11-23").unwrap(),
        percent: 30,
    }
}

#[tokio::test]
async fn a_top_unit_has_the_finished_days_and_a_unit_below_it_none() {
    let alice = running().await;
    let of = |unit: &str| weekly_limit(&alice.node, &id("acme"), &id(unit));
    assert_eq!(of("product"), Ok(WeeklyLimit::Read(vec![yesterday()])));
    assert_eq!(of("app"), Ok(WeeklyLimit::NotTheTopUnit));
    assert!(of("nowhere").is_err());
}

/// A KPI in percent, added to acme by the root.
fn with_kpi(alice: &Running) {
    let current = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let mut body = serde_json::to_value(&current.body).unwrap();
    body["kpis"] = json!([
        { "id": "limit", "label": "Limit", "kind": "business", "unit": "percent", "goodWhen": "lower" },
    ]);
    body["version"] = json!(current.body.version + 1);
    body["prev"] = json!(current.digest());
    let next: OrgDefinition = serde_json::from_value(body).unwrap();
    let signed =
        agency_proto::Signed::sign(agency_proto::Kind::Org, next, id("alice"), alice.node.key())
            .unwrap();
    alice.node.store().save_org(&signed).unwrap();
}

async fn call(alice: &Running, method: Method, path: &str, body: Option<Value>) {
    let (status, answer) = owner(alice, method, path, body).await;
    assert_eq!(status, 200, "{path}: {answer}");
}

/// Alice's node with `agency-node` attached at `unit`, a KPI linked to its output, and one read of it made.
async fn attached_at(unit: &str) -> Running {
    let alice = running().await;
    with_kpi(&alice);
    alice
        .node
        .update_config(|config| {
            let list = vec![PluginConfig::built_in(id("agency-node"))];
            *config = config.clone().with_plugins(list)
        })
        .unwrap();
    alice.describe_plugins().await.unwrap();
    let on = "/api/plugins/agency-node/on";
    call(&alice, Method::POST, on, Some(json!({}))).await;
    let attached = format!("/api/orgs/acme/units/{unit}/plugins/agency-node");
    let every = json!({ "everySeconds": 300 });
    call(&alice, Method::PUT, &attached, Some(every)).await;
    let link = json!({ "unit": unit, "plugin": "agency-node", "output": "weekly-limit-used" });
    let source = "/api/orgs/acme/kpis/limit/source";
    call(&alice, Method::PUT, source, Some(link)).await;
    assert_eq!(alice.read_plugins().await, 1);
    alice
}

/// The numbers kept for acme's KPIs.
fn entered(alice: &Running) -> Vec<(String, f64, Source)> {
    alice
        .node
        .store()
        .observations(&id("acme"))
        .unwrap()
        .into_iter()
        .map(|one| (one.date.as_str().to_owned(), one.value, one.source))
        .collect()
}

#[tokio::test]
async fn a_kpi_linked_to_the_output_takes_the_days_and_nothing_of_a_unit_is_read() {
    let alice = attached_at("product").await;
    let by = Source::Connector {
        name: "agency-node".into(),
    };
    assert_eq!(entered(&alice), [("2026-11-23".to_owned(), 30.0, by)]);
    let delivery = alice.delivery.0.lock().unwrap();
    assert!(delivery.asked.is_empty() && delivery.issues_asked.is_empty());
}

#[tokio::test]
async fn the_plugin_attached_below_a_top_unit_gives_nothing() {
    let alice = attached_at("app").await;
    assert!(entered(&alice).is_empty(), "{:?}", entered(&alice));
    let path = "/api/orgs/acme/units/app/plugins";
    let (status, panels) = owner(&alice, Method::GET, path, None).await;
    assert_eq!(status, 200, "{panels}");
    let said = panels.to_string();
    assert!(said.contains("Attach this plugin to a top unit."), "{said}");
}
