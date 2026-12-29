//! The plugin "delivery numbers" on a node ("Delivery numbers" of "The plugins built into the node" in
//! docs/protocol.md): it reads the delivery numbers of the team the attached unit itself holds and of nothing else,
//! asks the delivery source once a day when that is enough, and a KPI linked to one of its outputs takes the finished
//! days. All figures here are made up.
mod common;

use agency_core::config::{HostedTeam, PluginConfig};
use agency_core::delivery::{DeliveryFacts, MergedPullRequest};
use agency_core::plugins::delivery_days::{days_of, KeptFacts};
use agency_core::plugins::delivery_waits::waits_of;
use agency_core::ports::{DayWait, DeliveryDays, Issues, NotRead, OpenIssues, TeamDays, Wait};
use agency_proto::applied_decisions::AppliedDecision;
use agency_proto::clock::{self, Duration};
use agency_proto::observation::Source;
use agency_proto::org::OrgDefinition;
use agency_proto::{Date, EnvelopeId, EnvelopeKind};
use common::guests::with_guest;
use common::plugins::owner;
use common::{
    alice_on, id, memory_runtime, node_reading_through_the_cache, put_org_in_units, Running,
};
use reqwest::Method;
use serde_json::{json, Value};

fn at(raw: &str) -> agency_proto::clock::OffsetDateTime {
    clock::parse(raw).unwrap()
}

/// At the node's time (2026-11-24T12:00Z): a feature merged on the 23rd, an hour after it was opened.
fn facts() -> DeliveryFacts {
    DeliveryFacts {
        pull_requests: vec![MergedPullRequest {
            repo: "acme/app".into(),
            number: 1,
            title: "feat: a screen".into(),
            body: String::new(),
            opened_at: at("2026-11-23T08:00:00Z"),
            merged_at: at("2026-11-23T09:00:00Z"),
            first_commit_at: None,
            has_issue: false,
            issue_started_at: None,
            closes_incident: false,
            work_type: None,
            board: vec![],
        }],
        runs: vec![],
        age: None,
    }
}

/// `product` (no team) holds `app` and `ops` (no team); `app` holds `lib`, and `web` runs on another node. The node
/// hosts `app` and `lib`, each with a repository of its own.
async fn running() -> Running {
    let (alice, _) = with_guest().await;
    set_up(alice)
}

fn set_up(alice: Running) -> Running {
    alice
        .node
        .update_config(|config| {
            let app = config.teams.remove(0);
            let lib = HostedTeam::new(id("acme"), id("lib"), id("alice"), app.runtime.clone());
            config
                .teams
                .push(app.with_delivery(vec!["acme/app".into()]));
            config
                .teams
                .push(lib.with_delivery(vec!["acme/lib".into()]));
        })
        .unwrap();
    let here = json!({ "node": alice.url() });
    put_org_in_units(
        &alice,
        json!([
            { "id": "product", "label": "Product", "head": "alice" },
            { "id": "app", "label": "app", "parent": "product", "team": here },
            { "id": "lib", "label": "lib", "parent": "app", "team": here },
            { "id": "web", "label": "web", "parent": "product", "team": { "node": "http://127.0.0.1:1" } },
            { "id": "ops", "label": "ops", "parent": "product" }
        ]),
        json!([]),
        &[("alice", "product")],
        "product",
    );
    alice.delivery.0.lock().unwrap().facts = Some(Ok(facts()));
    alice
}

/// The repositories of every read the delivery source was asked for.
fn asked(alice: &Running) -> Vec<Vec<String>> {
    let state = alice.delivery.0.lock().unwrap();
    state
        .asked
        .iter()
        .map(|(site, _)| site.repos.clone())
        .collect()
}

async fn days(alice: &Running, kept: &KeptFacts, unit: &str) -> DeliveryDays {
    days_of(&alice.node, kept, &id("acme"), &id(unit))
        .await
        .unwrap()
}

/// The team of `unit`, which is read.
async fn team(alice: &Running, kept: &KeptFacts, unit: &str) -> TeamDays {
    match days(alice, kept, unit).await {
        DeliveryDays::Read(team) => team,
        other => panic!("{unit} is read: {other:?}"),
    }
}

fn counts(alice: &Running, open: u32, older: u32) {
    let issues = OpenIssues { open, older };
    alice.delivery.0.lock().unwrap().issues = Some(Ok(issues));
}

#[tokio::test]
async fn the_open_issues_are_those_of_the_units_own_repositories_now() {
    let alice = running().await;
    counts(&alice, 5, 2);
    let read = team(&alice, &KeptFacts::default(), "app").await;
    assert_eq!(read.today.as_str(), "2026-11-24");
    assert_eq!(
        read.issues,
        Issues::Counted(OpenIssues { open: 5, older: 2 })
    );
    let state = alice.delivery.0.lock().unwrap();
    let asked: Vec<_> = state
        .issues_asked
        .iter()
        .map(|(site, old)| (site.repos.clone(), clock::format(*old)))
        .collect();
    let own = vec!["acme/app".to_owned()];
    assert_eq!(asked, [(own, "2026-11-10T00:00:00Z".to_owned())]);
}

#[tokio::test]
async fn many_reads_in_a_cache_window_count_the_issues_once() {
    let (runtime, memory) = memory_runtime();
    let node = node_reading_through_the_cache("alice", runtime).await;
    let alice = set_up(alice_on(node, &memory));
    counts(&alice, 5, 2);
    let kept = KeptFacts::default();
    for _ in 0..3 {
        let read = team(&alice, &kept, "app").await;
        assert_eq!(
            read.issues,
            Issues::Counted(OpenIssues { open: 5, older: 2 })
        );
    }
    assert_eq!(alice.delivery.0.lock().unwrap().issues_asked.len(), 1);
}

#[tokio::test]
async fn a_team_that_shares_its_repositories_is_given_no_count_and_asks_for_none() {
    let alice = running().await;
    counts(&alice, 5, 2);
    alice
        .node
        .update_config(|config| {
            let app = config.teams.remove(0);
            config.teams.insert(0, app.with_team_value("Team", "app"));
        })
        .unwrap();
    let read = team(&alice, &KeptFacts::default(), "app").await;
    assert_eq!(read.issues, Issues::Shared);
    assert!(alice.delivery.0.lock().unwrap().issues_asked.is_empty());
}

#[tokio::test]
async fn open_issues_that_cannot_be_read_leave_the_days_read() {
    let alice = running().await;
    let read = team(&alice, &KeptFacts::default(), "app").await;
    assert_eq!(read.issues, Issues::NotRead);
    assert_eq!(read.days.len(), 30);
}

/// The line of a decision applied to `team` of acme yesterday, asked `seconds` before; no `seconds`, no time asked.
fn decided(alice: &Running, team: &str, byte: u8, seconds: Option<u32>) {
    let applied = at("2026-11-23T10:00:00Z");
    let line = AppliedDecision {
        id: EnvelopeId::from_bytes([byte; 16]),
        applied_at: clock::format(applied),
        asked_at: seconds.map(|seconds| clock::format(applied - Duration::seconds(seconds.into()))),
        kind: EnvelopeKind::Answer,
        target: "r-1".into(),
        member: id("alice"),
        device: id("d-1"),
        answered_for: None,
        text: None,
        choice: None,
    };
    let store = alice.node.store();
    store
        .append_applied(&id("acme"), &id(team), &line, 365, &alice.node.now_text())
        .unwrap();
}

#[tokio::test]
async fn the_waits_are_those_of_the_units_own_record_and_never_of_a_team_below_it() {
    let alice = running().await;
    decided(&alice, "app", 1, Some(60));
    decided(&alice, "app", 2, None);
    decided(&alice, "app", 3, Some(180));
    decided(&alice, "lib", 4, Some(9_000));
    let of = |unit: &str| waits_of(&alice.node, &id("acme"), &id(unit)).unwrap();
    let wait = Wait {
        median_seconds: 120,
        decisions: 2,
    };
    let date = Date::parse("2026-11-23").unwrap();
    assert_eq!(of("app"), [DayWait { date, wait }]);
    assert!(
        of("product").is_empty(),
        "a unit without a team has none of those below"
    );
    assert!(
        of("web").is_empty(),
        "a team that runs elsewhere keeps its record there"
    );
}

#[tokio::test]
async fn a_day_the_machine_slept_through_is_not_given_from_what_was_read_the_evening_before() {
    let (runtime, memory) = memory_runtime();
    let node = node_reading_through_the_cache("alice", runtime).await;
    let alice = set_up(alice_on(node, &memory));
    let kept = KeptFacts::default();
    alice.clock.set("2026-11-23T23:00:00Z");
    team(&alice, &kept, "app").await;
    // Asleep until the morning: the facts of the evening are served while they are read again.
    alice.clock.set("2026-11-24T08:00:00Z");
    let read = team(&alice, &kept, "app").await;
    assert_eq!(read.days.last().unwrap().date.as_str(), "2026-11-22");
}

#[tokio::test]
async fn a_unit_reads_its_own_team_and_never_one_below_it() {
    let alice = running().await;
    let found = team(&alice, &KeptFacts::default(), "app").await.days;
    assert_eq!(found.len(), 30);
    assert_eq!(found[0].date.as_str(), "2026-10-25");
    assert_eq!(found[29].date.as_str(), "2026-11-23");
    assert_eq!(found[29].new_features_merged, 1);
    assert_eq!(
        asked(&alice),
        [["acme/app"]],
        "lib is below app and not read"
    );
}

#[tokio::test]
async fn a_unit_with_no_team_here_reads_nothing_whatever_is_below_it() {
    let alice = running().await;
    let kept = KeptFacts::default();
    assert_eq!(days(&alice, &kept, "product").await, DeliveryDays::NoTeam);
    assert_eq!(days(&alice, &kept, "ops").await, DeliveryDays::NoTeam);
    assert_eq!(
        days(&alice, &kept, "web").await,
        DeliveryDays::OnAnotherNode
    );
    assert!(days_of(&alice.node, &kept, &id("acme"), &id("nowhere"))
        .await
        .is_err());
    assert!(asked(&alice).is_empty(), "{:?}", asked(&alice));
}

#[tokio::test]
async fn facts_that_saw_every_finished_day_are_read_once_a_day() {
    let alice = running().await;
    let kept = KeptFacts::default();
    for _ in 0..3 {
        days(&alice, &kept, "app").await;
    }
    assert_eq!(asked(&alice).len(), 1);
    days(&alice, &kept, "lib").await;
    assert_eq!(
        asked(&alice),
        [["acme/app"], ["acme/lib"]],
        "what is kept of one team is not given for another"
    );
    alice.clock.advance(Duration::days(1));
    alice.delivery.0.lock().unwrap().age = Some(std::time::Duration::from_secs(60));
    days(&alice, &kept, "app").await;
    days(&alice, &kept, "app").await;
    assert_eq!(
        asked(&alice).len(),
        3,
        "another day, another read, and one read today is kept"
    );
    alice
        .node
        .update_config(|config| {
            let app = config.teams.remove(0);
            config
                .teams
                .insert(0, app.with_delivery(vec!["acme/other".into()]));
        })
        .unwrap();
    days(&alice, &kept, "app").await;
    assert_eq!(
        asked(&alice).last().unwrap(),
        &["acme/other"],
        "what is kept of the old repositories is not given for the new ones"
    );
}

#[tokio::test]
async fn facts_read_before_a_day_was_over_give_no_number_for_it_and_are_read_again() {
    let alice = running().await;
    alice.delivery.0.lock().unwrap().age = Some(std::time::Duration::from_secs(13 * 3600));
    let kept = KeptFacts::default();
    let found = team(&alice, &kept, "app").await.days;
    assert_eq!(found.last().unwrap().date.as_str(), "2026-11-22");
    days(&alice, &kept, "app").await;
    assert_eq!(asked(&alice).len(), 2);
}

#[tokio::test]
async fn a_source_that_fails_or_a_team_with_no_repository_is_not_read() {
    let alice = running().await;
    alice.delivery.0.lock().unwrap().facts = Some(Err("secret words of GitHub".into()));
    let read = days(&alice, &KeptFacts::default(), "app").await;
    assert_eq!(read, DeliveryDays::NotRead(NotRead::NotAvailable));
    alice
        .node
        .update_config(|config| {
            let lib = config.teams.remove(1);
            let bare = HostedTeam::new(lib.org, lib.team, id("alice"), lib.runtime);
            config.teams.push(bare);
        })
        .unwrap();
    let read = days(&alice, &KeptFacts::default(), "lib").await;
    assert_eq!(read, DeliveryDays::NotRead(NotRead::NoRepositories));
    assert_eq!(asked(&alice).len(), 1);
}

/// A KPI that counts, added to acme by the root.
fn with_kpi(alice: &Running) {
    let current = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let mut body = serde_json::to_value(&current.body).unwrap();
    body["kpis"] = json!([
        { "id": "features", "label": "Features", "kind": "product", "unit": "count", "goodWhen": "higher" },
    ]);
    body["version"] = json!(current.body.version + 1);
    body["prev"] = json!(current.digest());
    let next: OrgDefinition = serde_json::from_value(body).unwrap();
    let signed =
        agency_proto::Signed::sign(agency_proto::Kind::Org, next, id("alice"), alice.node.key())
            .unwrap();
    alice.node.store().save_org(&signed).unwrap();
}

async fn call(alice: &Running, method: Method, path: &str, body: Option<Value>) -> Value {
    let (status, answer) = owner(alice, method, path, body).await;
    assert_eq!(status, 200, "{path}: {answer}");
    answer
}

#[tokio::test]
async fn a_kpi_linked_to_an_output_takes_the_finished_days_of_the_units_team() {
    let alice = running().await;
    with_kpi(&alice);
    alice
        .node
        .update_config(|config| {
            let list = vec![PluginConfig::built_in(id("agency-delivery"))];
            *config = config.clone().with_plugins(list)
        })
        .unwrap();
    alice.describe_plugins().await.unwrap();
    let on = "/api/plugins/agency-delivery/on";
    call(&alice, Method::POST, on, Some(json!({}))).await;
    let attached = "/api/orgs/acme/units/app/plugins/agency-delivery";
    let every = json!({ "everySeconds": 300 });
    call(&alice, Method::PUT, attached, Some(every)).await;
    let link =
        json!({ "unit": "app", "plugin": "agency-delivery", "output": "new-features-merged" });
    let source = "/api/orgs/acme/kpis/features/source";
    call(&alice, Method::PUT, source, Some(link)).await;
    assert_eq!(alice.read_plugins().await, 1);
    let entered = alice.node.store().observations(&id("acme")).unwrap();
    assert_eq!(entered.len(), 30);
    let last = entered.last().unwrap();
    assert_eq!(last.date.as_str(), "2026-11-23");
    assert_eq!(last.value, 1.0);
    assert_eq!(
        last.source,
        Source::Connector {
            name: "agency-delivery".into()
        }
    );
    assert_eq!(asked(&alice), [["acme/app"]]);
}
