//! The weekly budgets of several units set in one version with one signature (`agency unit-budget`): one presence prompt, all
//! or none, a unit with a plan refused, what is already as asked left and named, and said in words the root reads.
mod common;

use agency_core::change_words::describe;
use agency_core::error::ErrorKind;
use agency_core::units::set_budgets;
use agency_proto::org::{Allocation, TeamPlan};
use agency_proto::Id;
use common::{alice, id, put_org_in_units, Running};
use serde_json::json;

/// product > app (a team, here), web and studio, written in units, with no budget.
async fn in_units() -> Running {
    let (alice, _) = alice().await;
    let node = alice.url();
    put_org_in_units(
        &alice,
        json!([
            { "id": "product", "label": "Product", "head": "alice" },
            { "id": "app", "label": "App", "parent": "product", "team": { "node": node } },
            { "id": "web", "label": "Web", "parent": "product" },
            { "id": "studio", "label": "Studio", "parent": "product" },
        ]),
        json!([]),
        &[("alice", "product")],
        "product",
    );
    alice
}

fn budget_of(alice: &Running, unit: &str) -> Option<u32> {
    let doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    doc.body.unit_budget(&id(unit))
}

fn version(alice: &Running) -> u64 {
    alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
        .version
}

fn budgets(entries: &[(&str, Option<u32>)]) -> Vec<(Id, Option<u32>)> {
    entries.iter().map(|(unit, usd)| (id(unit), *usd)).collect()
}

#[tokio::test]
async fn several_units_are_signed_in_one_version_with_one_presence_prompt() {
    let alice = in_units().await;
    alice.root_keys.ask_presence(true);
    let before = version(&alice);
    let (doc, set) = set_budgets(
        &alice.node,
        &id("acme"),
        budgets(&[
            ("product", Some(1000)),
            ("app", Some(200)),
            ("web", Some(300)),
        ]),
    )
    .unwrap();
    assert_eq!(set.changed.len(), 3);
    assert!(set.unchanged.is_empty());
    assert_eq!(
        alice.root_keys.prompts().len(),
        1,
        "one prompt for three budgets"
    );
    assert_eq!(doc.body.version, before + 1, "one version");
    assert_eq!(
        [
            budget_of(&alice, "product"),
            budget_of(&alice, "app"),
            budget_of(&alice, "web"),
            budget_of(&alice, "studio")
        ],
        [Some(1000), Some(200), Some(300), None]
    );
}

#[tokio::test]
async fn one_unit_the_org_refuses_sets_none_of_them() {
    let alice = in_units().await;
    let before = version(&alice);
    for (what, asked, kind) in [
        (
            "a unit that does not exist",
            budgets(&[("web", Some(5)), ("nowhere", Some(5))]),
            ErrorKind::NotFound,
        ),
        (
            "a unit named twice",
            budgets(&[("web", Some(5)), ("web", Some(6))]),
            ErrorKind::BadRequest,
        ),
        (
            "a budget above the most",
            budgets(&[("web", Some(5)), ("studio", Some(1_000_001))]),
            ErrorKind::BadRequest,
        ),
        ("no unit", budgets(&[]), ErrorKind::BadRequest),
    ] {
        let refused = set_budgets(&alice.node, &id("acme"), asked).unwrap_err();
        assert_eq!(refused.kind, kind, "{what}: {}", refused.message);
        assert_eq!(version(&alice), before, "{what}: nothing is signed");
        assert_eq!(budget_of(&alice, "web"), None, "{what}: web is as it was");
    }
}

#[tokio::test]
async fn a_unit_with_a_plan_has_its_plan_s_budget_and_none_of_its_own() {
    let alice = in_units().await;
    let plan = TeamPlan::new(
        Allocation {
            new_feature: 100,
            improvement: 0,
            maintenance: 0,
            debt: 0,
            incident: 0,
        },
        120,
    );
    agency_core::departments::plan_team(&alice.node, &id("acme"), &id("app"), Some(plan)).unwrap();
    let before = version(&alice);
    let refused = set_budgets(
        &alice.node,
        &id("acme"),
        budgets(&[("web", Some(5)), ("app", Some(50))]),
    )
    .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::BadRequest);
    assert!(
        refused.message.contains("app") && refused.message.contains("team-plan"),
        "names the unit and where its budget is set: {}",
        refused.message
    );
    assert_eq!(version(&alice), before);
    assert_eq!(budget_of(&alice, "app"), Some(120), "the plan's");
}

#[tokio::test]
async fn a_unit_already_as_asked_is_left_and_named_and_when_none_changes_it_is_a_conflict() {
    let alice = in_units().await;
    set_budgets(&alice.node, &id("acme"), budgets(&[("web", Some(300))])).unwrap();
    let (_, set) = set_budgets(
        &alice.node,
        &id("acme"),
        budgets(&[("web", Some(300)), ("studio", Some(50))]),
    )
    .unwrap();
    assert_eq!(set.changed, [id("studio")]);
    assert_eq!(set.unchanged, [id("web")]);
    let before = version(&alice);
    let refused =
        set_budgets(&alice.node, &id("acme"), budgets(&[("web", Some(300))])).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict);
    assert_eq!(version(&alice), before);
    // A budget is taken away with none, and a unit with no budget asked for none is already as asked.
    set_budgets(&alice.node, &id("acme"), budgets(&[("web", None)])).unwrap();
    assert_eq!(budget_of(&alice, "web"), None);
    let refused = set_budgets(&alice.node, &id("acme"), budgets(&[("web", None)])).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict);
}

#[tokio::test]
async fn what_the_units_below_were_given_may_pass_the_unit_s_own_and_is_not_refused() {
    let alice = in_units().await;
    set_budgets(
        &alice.node,
        &id("acme"),
        budgets(&[
            ("product", Some(100)),
            ("web", Some(80)),
            ("studio", Some(80)),
        ]),
    )
    .unwrap();
    assert_eq!(
        budget_of(&alice, "product"),
        Some(100),
        "160 given of 100: told, not refused"
    );
}

#[tokio::test]
async fn an_org_written_with_departments_has_no_unit_to_set_and_is_told_how_to_move() {
    let (alice, _) = alice().await;
    let refused = set_budgets(&alice.node, &id("acme"), budgets(&[("app", Some(5))])).unwrap_err();
    assert!(refused.message.contains("units"), "{}", refused.message);
}

#[tokio::test]
async fn the_root_is_told_each_budget_in_words_and_never_an_unnamed_change() {
    let alice = in_units().await;
    let before = alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body;
    let (doc, _) = set_budgets(&alice.node, &id("acme"), budgets(&[("web", Some(300))])).unwrap();
    let said = describe(Some(&before), &doc.body);
    assert!(
        said.contains("set a weekly budget of 300 USD for unit web"),
        "{said}"
    );
    let (cleared, _) = set_budgets(&alice.node, &id("acme"), budgets(&[("web", None)])).unwrap();
    let said = describe(Some(&doc.body), &cleared.body);
    assert!(
        said.contains("clear the weekly budget of unit web"),
        "{said}"
    );
}
