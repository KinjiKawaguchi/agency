//! One thing that changed, and what its line must not leave out: a part of a plan, where something was, and who a participant
//! is when two things have one id.
use super::complete_tests::{definition, read, set};
use super::{every_change, every_change_with_fields};
use agency_proto::history::{ChangeOutcome, ChangeSubject, HistoryChange, NamedId};
use agency_proto::Id;
use serde_json::{json, Value};

/// A team with a plan, which aims at two KPIs.
fn with_a_plan() -> Value {
    let mut base = definition();
    let plan = json!({ "weeklyBudgetUsd": 50, "aims": [aim("app#1", "speed"), aim("app#2", "cost")],
        "allocation": { "newFeature": 100, "improvement": 0, "maintenance": 0, "debt": 0, "incident": 0 } });
    set(&mut base, "/units/0", "plan", &plan);
    base
}

fn aim(epic: &str, kpi: &str) -> Value {
    json!({ "epic": epic, "kpi": kpi })
}

fn with(base: &Value, at: &str, field: &str, value: Value) -> Value {
    let mut after = base.clone();
    set(&mut after, at, field, &value);
    after
}

fn said(before: &Value, after: &Value) -> Vec<String> {
    every_change(&read(before), &read(after))
}

fn only_line(before: &Value, after: &Value) -> (String, HistoryChange) {
    let mut all = every_change_with_fields(&read(before), &read(after));
    assert_eq!(all.len(), 1, "{all:?}");
    all.remove(0)
}

/// The shares of a plan decide what a team works on, with its budget and its aims as they were.
#[test]
fn another_division_of_the_work_is_said_alone() {
    let before = with_a_plan();
    let shares = json!({ "newFeature": 50, "improvement": 20, "maintenance": 15, "debt": 10, "incident": 5 });
    let after = with(&before, "/units/0/plan", "allocation", shares);
    let words = "plan the work of team dev as 50% new features, 20% improvement, 15% maintenance, 10% debt, 5% incidents";
    assert_eq!(said(&before, &after), [words]);
}

#[test]
fn an_aim_that_is_set_or_taken_off_is_said_alone() {
    let both = with_a_plan();
    let one = with(
        &both,
        "/units/0/plan",
        "aims",
        json!([aim("app#1", "speed")]),
    );
    assert_eq!(
        said(&both, &one),
        ["take the aim at KPI cost off project \"app#2\" of team dev"]
    );
    assert_eq!(
        said(&one, &both),
        ["aim project \"app#2\" of team dev at KPI cost"]
    );
}

/// The same aims in another order are another version to sign, and no single aim says so.
#[test]
fn aims_in_another_order_are_a_change_of_the_team() {
    let before = with_a_plan();
    let turned = json!([aim("app#2", "cost"), aim("app#1", "speed")]);
    let (words, fields) = only_line(&before, &with(&before, "/units/0/plan", "aims", turned));
    assert_eq!(words, "change team dev");
    assert_eq!((fields.became, fields.says_all), (None, Some(false)));
}

/// What is taken out of a unit says by name which one that was, since it is in none that could be looked up.
#[test]
fn what_is_taken_out_of_a_unit_says_which_one_by_name() {
    let inside = with(&definition(), "/units/1", "parent", json!("dev"));
    let outside = with(&inside, "/units/1", "parent", Value::Null);
    let (words, fields) = only_line(&inside, &outside);
    assert_eq!(words, "take department qa out of unit dev");
    let dev = NamedId::new(Id::parse("dev").unwrap(), Some("Dev"));
    assert_eq!(fields.was, Some(ChangeOutcome::InUnit(dev)));
    assert_eq!(fields.unit, None);
    let (words, fields) = only_line(&outside, &inside);
    assert_eq!(words, "move department qa to unit dev");
    assert_eq!(fields.was, None);
}

/// Nothing keeps the ids of agents, members, seats and external parties apart: of two with one id, neither is named.
#[test]
fn a_participant_that_may_be_two_things_is_said_by_its_id_alone() {
    let mut before = definition();
    let party = json!([{ "id": "helper", "label": "Helper" }]);
    set(&mut before, "", "seats", &party);
    let part = |base: &Value| {
        with(
            base,
            "/units/0/team",
            "participants",
            json!({ "draw": "helper" }),
        )
    };
    let (words, fields) = only_line(&before, &part(&before));
    assert_eq!(words, "say that draw of team dev is seat helper");
    let Some(ChangeOutcome::TakesPart(known)) = fields.became else {
        panic!("no participant: {fields:?}");
    };
    assert_eq!(known.kind, Some(ChangeSubject::Seat));

    let outside = json!([{ "id": "helper", "label": "Other", "relays": ["alice"] }]);
    set(&mut before, "", "externals", &outside);
    let (words, fields) = only_line(&before, &part(&before));
    assert_eq!(words, "say that draw of team dev is helper");
    let Some(ChangeOutcome::TakesPart(known)) = fields.became else {
        panic!("no participant: {fields:?}");
    };
    assert_eq!((known.kind, known.known_as.name), (None, None));
}
