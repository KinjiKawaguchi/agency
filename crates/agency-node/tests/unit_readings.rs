//! Where a unit's targets stand by the unit's own numbers ("A unit's readings" in docs/protocol.md): a figure is a
//! unit's only when a plugin attached to it gave it, the org's numbers never stand in, and nobody but the owner reads.
//! All figures and names here are made up.
mod common;

use agency_core::outcomes::record_linked;
use agency_core::{departments, kpis, targets};
use agency_proto::clock::{self, Duration};
use agency_proto::observation::ObservationInput;
use agency_proto::org::{Allocation, TeamPlan};
use agency_proto::outcome::{GoodWhen, Kpi, KpiKind, KpiUnit};
use agency_proto::reading::ReadingState;
use agency_proto::target::{Target, TargetValue};
use agency_proto::timestamp::Date;
use agency_proto::unit_reading::{FigureState, TargetReading, UnitReadings};
use agency_proto::view::EpicForecast;
use agency_proto::Timestamp;
use common::guests::{call, with_guest_and_runtime, Runtime, CAROL};
use common::plugin_reads::{answer, attach, deps, described, plugin_on};
use common::plugins::owner;
use common::{id, Running};
use reqwest::Method;
use serde_json::{json, Value};
use tempfile::TempDir;

const OF_PRODUCT: &str = "/api/orgs/acme/units/product/readings";
const SOURCE: &str = "/api/orgs/acme/kpis/open-work/source";
const OBSERVATIONS: &str = "/api/orgs/acme/outcomes/observations";

/// The day `back` days before the node's today.
fn day(alice: &Running, back: i64) -> String {
    clock::format(alice.node.now() - Duration::days(back))[..10].to_owned()
}

fn set_target(alice: &Running, unit: &str, value: &str) {
    let target = Target::new(
        id("open-work"),
        TargetValue::parse(value).unwrap(),
        Date::parse("2027-03-31").unwrap(),
    );
    targets::set(&alice.node, &id("acme"), &id(unit), target).unwrap();
}

/// Alice's org in units, `product` and her team `app` below it, each with a target for the KPI `open-work`; carol a
/// guest; and a plugin `deps`, described and on, attached to no unit yet. `plugin_on` is what moves the org to units.
async fn alice_with_targets() -> (Running, Runtime, TempDir) {
    let (alice, _, memory) = with_guest_and_runtime().await;
    let dir = plugin_on(&alice, deps).await;
    let kpi = Kpi {
        id: id("open-work"),
        label: "Open work".into(),
        kind: KpiKind::Product,
        unit: KpiUnit::Count,
        good_when: GoodWhen::Lower,
        shown_to_teams: false,
    };
    kpis::add(&alice.node, &id("acme"), kpi).unwrap();
    set_target(&alice, "product", "10");
    set_target(&alice, "app", "2");
    (alice, memory, dir)
}

/// The plugin declares the output `open`, is attached to `app`, and answers `numbers`.
async fn with_output(alice: &Running, dir: &TempDir, numbers: Value) {
    let mut given = described(true);
    given["outputs"] = json!([{ "id": "open", "label": "Open", "unit": "count" }]);
    std::fs::write(dir.path().join("describe.json"), given.to_string()).unwrap();
    let mut read = answer();
    read["numbers"] = numbers;
    std::fs::write(dir.path().join("answer.json"), read.to_string()).unwrap();
    alice.describe_plugins().await.unwrap();
    attach(alice, json!({ "settings": { "repos": ["acme/app"] } })).await;
}

/// The number 3 of the output `open`, for yesterday.
fn yesterdays(alice: &Running) -> Value {
    json!([{ "output": "open", "date": day(alice, 1), "value": "3" }])
}

async fn link_to_app(alice: &Running) {
    let link = json!({ "unit": "app", "plugin": "deps", "output": "open" });
    let (status, made) = owner(alice, Method::PUT, SOURCE, Some(link)).await;
    assert_eq!(status, 200, "{made}");
    alice.read_plugins().await;
}

/// A number of the org, entered by hand.
async fn enter(alice: &Running, date: &str, value: f64) {
    let input = json!({ "kpi": "open-work", "date": date, "value": value });
    let (status, answer) = owner(alice, Method::POST, OBSERVATIONS, Some(input)).await;
    assert_eq!(status, 200, "{answer}");
}

async fn read(alice: &Running, path: &str) -> UnitReadings {
    let (status, answer) = owner(alice, Method::GET, path, None).await;
    assert_eq!(status, 200, "{answer}");
    serde_json::from_value::<UnitReadings>(answer).unwrap()
}

/// The reading of the one target of `unit`.
fn of<'a>(readings: &'a UnitReadings, unit: &str) -> &'a TargetReading {
    let found = readings.units.iter().find(|one| one.unit == id(unit));
    &found.unwrap().targets[0]
}

fn points(reading: &TargetReading) -> Vec<(String, f64)> {
    reading
        .points
        .iter()
        .map(|one| (one.date.as_str().to_owned(), one.value))
        .collect()
}

#[tokio::test]
async fn a_units_figure_is_of_its_own_plugin_alone_and_the_orgs_numbers_never_stand_in() {
    let (alice, _, dir) = alice_with_targets().await;
    enter(&alice, &day(&alice, 2), 100.0).await;
    with_output(&alice, &dir, yesterdays(&alice)).await;

    let unlinked = read(&alice, OF_PRODUCT).await;
    let units: Vec<&str> = unlinked.units.iter().map(|one| one.unit.as_str()).collect();
    assert_eq!(units, ["product", "app"]);
    for unit in ["product", "app"] {
        let reading = of(&unlinked, unit);
        assert_eq!(reading.figure, FigureState::NotLinked, "{unit}");
        assert_eq!((&reading.first, &reading.latest), (&None, &None), "{unit}");
        assert_eq!(points(reading), [], "{unit}");
    }

    link_to_app(&alice).await;
    let linked = read(&alice, OF_PRODUCT).await;
    let app = of(&linked, "app");
    assert_eq!(app.figure, FigureState::Known);
    assert_eq!(points(app), [(day(&alice, 1), 3.0)]);
    assert_eq!(app.first, app.latest);
    assert_eq!(app.latest.as_ref().map(|one| one.value), Some(3.0));
    // The unit above has no plugin of its own: the figure of the unit below is not its figure.
    assert_eq!(of(&linked, "product").figure, FigureState::NotLinked);
    // Asked for the unit below, the answer is of that unit alone.
    let below = read(&alice, "/api/orgs/acme/units/app/readings").await;
    assert_eq!(below.units.len(), 1);
    assert_eq!(below.units[0].unit, id("app"));
}

#[tokio::test]
async fn a_link_with_no_number_yet_says_so() {
    let (alice, _, dir) = alice_with_targets().await;
    with_output(&alice, &dir, json!([])).await;
    link_to_app(&alice).await;
    let readings = read(&alice, OF_PRODUCT).await;
    assert_eq!(of(&readings, "app").figure, FigureState::NoNumber);
}

/// The plugin's read and the owner's change of a link run side by side: a number of the link that was removed would
/// count for whatever the KPI is linked to next.
#[tokio::test]
async fn a_number_of_a_link_that_no_longer_stands_is_not_entered() {
    let (alice, _, dir) = alice_with_targets().await;
    with_output(&alice, &dir, json!([])).await;
    link_to_app(&alice).await;
    let link = alice.node.store().kpi_sources().unwrap().sources[0].clone();
    let org = id("acme");
    let number = |back: i64| ObservationInput {
        kpi: id("open-work"),
        date: Date::parse(&day(&alice, back)).unwrap(),
        value: 7.0,
        note: None,
        connector: Some("deps".into()),
    };

    let entered = record_linked(&alice.node, &org, number(2), &link).await;
    assert!(entered.unwrap().is_some());

    let (status, answer) = owner(&alice, Method::DELETE, SOURCE, None).await;
    assert_eq!(status, 204, "{answer}");
    let entered = record_linked(&alice.node, &org, number(1), &link).await;
    assert_eq!(entered.unwrap(), None);
}

#[tokio::test]
async fn the_finished_work_aimed_at_the_kpi_is_read_against_the_units_numbers_alone() {
    let (alice, memory, _dir) = alice_with_targets().await;
    let (org, app) = (id("acme"), id("app"));
    let allocation = Allocation {
        new_feature: 40,
        improvement: 20,
        maintenance: 20,
        debt: 15,
        incident: 5,
    };
    departments::plan_team(
        &alice.node,
        &org,
        &app,
        Some(TeamPlan::new(allocation, 500)),
    )
    .unwrap();
    for reference in ["app#10", "app#12"] {
        kpis::aim(&alice.node, &org, &app, reference.into(), &id("open-work")).unwrap();
    }
    let epic = |reference: &str, done: u32, done_at: Option<&str>| EpicForecast {
        reference: reference.into(),
        title: format!("Epic {reference}"),
        total: 3,
        done,
        doing: 0,
        remaining_points: 0,
        blocked: vec![],
        forecast: None,
        done_at: done_at.map(|at| Timestamp::parse(at).unwrap()),
        basis: "test".into(),
    };
    memory.lock().unwrap().epics = vec![
        epic("app#10", 3, Some("2026-10-20T10:00:00Z")),
        epic("app#12", 1, None),
    ];
    // Numbers of the org around the ship day, which are no unit's.
    enter(&alice, "2026-10-15", 40.0).await;
    enter(&alice, "2026-11-10", 44.0).await;
    let readings = read(&alice, OF_PRODUCT).await;
    for unit in ["product", "app"] {
        let work = &of(&readings, unit).work;
        let listed: Vec<&str> = work.iter().map(|one| one.epic.as_str()).collect();
        assert_eq!(listed, ["app#10"], "{unit}: the unfinished one is left out");
        assert_eq!(work[0].state, ReadingState::NoBaseline, "{unit}");
        assert_eq!((&work[0].before, &work[0].after), (&None, &None), "{unit}");
    }
}

#[tokio::test]
async fn nobody_but_the_owner_reads_a_units_figures() {
    let (alice, _, _dir) = alice_with_targets().await;
    let (status, answer): (u16, Value) = call(&alice, Method::GET, OF_PRODUCT, CAROL, None).await;
    assert_eq!(status, 403, "{answer}");
    let (status, answer) = owner(
        &alice,
        Method::GET,
        "/api/orgs/acme/units/web/readings",
        None,
    )
    .await;
    assert_eq!(status, 404, "{answer}");
}

/// The plugin attached to `product` too, and the KPI linked to that attachment.
async fn link_to_product(alice: &Running) {
    let attached = json!({
        "limits": [{ "rule": "critical", "limit": "0" }],
        "everySeconds": 300,
        "settings": { "repos": ["acme/web"] },
    });
    let path = "/api/orgs/acme/units/product/plugins/deps";
    let (status, made) = owner(alice, Method::PUT, path, Some(attached)).await;
    assert_eq!(status, 200, "{made}");
    let link = json!({ "unit": "product", "plugin": "deps", "output": "open" });
    let (status, made) = owner(alice, Method::PUT, SOURCE, Some(link)).await;
    assert_eq!(status, 200, "{made}");
}

/// `app`'s number of yesterday is entered, and the KPI then linked to `product`, `later` after it.
async fn figure_after_a_move(later: Duration) -> (FigureState, FigureState) {
    let (alice, _, dir) = alice_with_targets().await;
    with_output(&alice, &dir, yesterdays(&alice)).await;
    link_to_app(&alice).await;
    let before = read(&alice, OF_PRODUCT).await;
    assert_eq!(of(&before, "app").figure, FigureState::Known);
    alice.clock.advance(later);
    link_to_product(&alice).await;
    let readings = read(&alice, OF_PRODUCT).await;
    (of(&readings, "app").figure, of(&readings, "product").figure)
}

#[tokio::test]
async fn a_moved_link_hands_the_next_unit_none_of_the_numbers_entered_before() {
    let figures = figure_after_a_move(Duration::seconds(1)).await;
    assert_eq!(figures, (FigureState::NotLinked, FigureState::NoNumber));
}

/// The node's time is kept in whole seconds.
#[tokio::test]
async fn a_link_moved_in_the_second_of_a_number_does_not_hand_it_on() {
    let figures = figure_after_a_move(Duration::ZERO).await;
    assert_eq!(figures, (FigureState::NotLinked, FigureState::NoNumber));
}

/// A KPI unlinked by a node that did not keep the starts yet has numbers, and nothing says whose they are.
#[tokio::test]
async fn a_first_link_takes_no_number_that_was_there_before_the_starts_were_kept() {
    let (alice, _, dir) = alice_with_targets().await;
    with_output(&alice, &dir, yesterdays(&alice)).await;
    link_to_app(&alice).await;
    let (status, answer) = owner(&alice, Method::DELETE, SOURCE, None).await;
    assert_eq!(status, 204, "{answer}");
    let none = agency_core::plugins::LinkStarts::default();
    alice.node.store().save_kpi_link_starts(&none).unwrap();
    alice.clock.advance(Duration::seconds(1));
    link_to_product(&alice).await;
    let readings = read(&alice, OF_PRODUCT).await;
    assert_eq!(of(&readings, "product").figure, FigureState::NoNumber);
}

/// A link that stood when the node began to keep the starts takes its earlier numbers as its own, also after it is
/// taken away and made again: by unlinking the KPI, or by detaching the plugin.
#[tokio::test]
async fn a_link_that_stood_before_the_starts_keeps_its_numbers_when_it_is_made_again() {
    const ATTACHED: &str = "/api/orgs/acme/units/app/plugins/deps";
    for taken_away in [SOURCE, ATTACHED] {
        let (alice, _, dir) = alice_with_targets().await;
        with_output(&alice, &dir, yesterdays(&alice)).await;
        link_to_app(&alice).await;
        let none = agency_core::plugins::LinkStarts::default();
        alice.node.store().save_kpi_link_starts(&none).unwrap();
        let (status, answer) = owner(&alice, Method::DELETE, taken_away, None).await;
        assert_eq!(status, 204, "{taken_away}: {answer}");
        attach(&alice, json!({ "settings": { "repos": ["acme/app"] } })).await;
        link_to_app(&alice).await;
        let readings = read(&alice, OF_PRODUCT).await;
        let figure = of(&readings, "app").figure;
        assert_eq!(figure, FigureState::Known, "{taken_away}");
    }
}
