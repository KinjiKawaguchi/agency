//! A unit that becomes a team, or stops being one, in the version that also moves it, gives it another head, name or plan:
//! each of these is said, from what it was.
use super::complete_tests::{definition, read, set};
use super::{describe, every_change};
use serde_json::{json, Value};

/// The sentences of the version that makes `after` of `before`.
fn said(before: &Value, after: &Value) -> Vec<String> {
    every_change(&read(before), &read(after))
}

fn plan() -> Value {
    json!({ "weeklyBudgetUsd": 50, "aims": [{ "epic": "app#1", "kpi": "speed" }],
        "allocation": { "newFeature": 100, "improvement": 0, "maintenance": 0, "debt": 0, "incident": 0 } })
}

/// The unit `app`, a department in `dev` that alice heads, and a team in `ops` with a plan that scout heads.
fn both() -> [Value; 2] {
    let with = |app: Value| {
        let mut all = definition();
        let units = all["units"].as_array_mut().unwrap();
        units.push(json!({ "id": "ops", "label": "Ops" }));
        units.push(app);
        all
    };
    [
        with(json!({ "id": "app", "label": "App", "parent": "dev", "head": "alice" })),
        with(
            json!({ "id": "app", "label": "Mobile", "parent": "ops", "head": "scout", "plan": plan(),
            "team": { "node": "https://host.example" } }),
        ),
    ]
}

#[test]
fn a_department_that_becomes_a_team_says_what_changes_of_it() {
    let [department, team] = both();
    assert_eq!(
        said(&department, &team),
        [
            "remove department app, which is a team now",
            "add team app (\"Mobile\") to unit ops, which was a department",
            "move team app from unit dev to unit ops",
            "plan a weekly budget of 50 USD for team app",
            "plan the work of team app as 100% new features, 0% improvement, 0% maintenance, 0% debt, 0% incidents",
            "aim project \"app#1\" of team app at KPI speed",
            "rename team app from \"App\" to \"Mobile\"",
            "place team app on the node https://host.example",
            "make scout the head of team app",
        ]
    );
}

#[test]
fn a_team_that_becomes_a_department_says_what_changes_of_it() {
    let [department, team] = both();
    assert_eq!(
        said(&team, &department),
        [
            "add department app (\"App\") to unit dev, which was a team",
            "remove team app, which is a department now",
            "make alice the head of department app",
            "move department app from unit ops to unit dev",
            "take away the plan of team app, with its weekly budget of 50 USD",
            "take the aim at KPI speed off project \"app#1\" of team app",
            "rename department app from \"Mobile\" to \"App\"",
        ]
    );
}

#[test]
fn a_unit_that_only_turns_says_no_more_than_that() {
    let [department, _] = both();
    let mut team = department.clone();
    set(
        &mut team,
        "/units/3",
        "team",
        &json!({ "node": "https://host.example" }),
    );
    let placed = "place team app on the node https://host.example";
    let added = "add team app (\"App\") to unit dev, which was a department";
    let turned = ["remove department app, which is a team now", added, placed];
    assert_eq!(said(&department, &team), turned);
    assert_eq!(
        said(&team, &department),
        [
            "add department app (\"App\") to unit dev, which was a team",
            "remove team app, which is a department now"
        ]
    );
}

/// In a definition not written in units a department and a team may share an id: where one of the two goes, the other is
/// what it was, and nothing is said of it.
#[test]
fn of_a_department_and_a_team_with_one_id_neither_becomes_the_other() {
    let org = |departments: Value, teams: Value| {
        let mut all = definition();
        for field in ["shape", "units", "agents", "nodes"] {
            set(&mut all, "", field, &Value::Null);
        }
        set(&mut all, "/root", "agentDelegations", &Value::Null);
        set(&mut all, "", "departments", &departments);
        set(&mut all, "", "teams", &teams);
        all
    };
    let (department, team) = (
        json!([{ "id": "app", "label": "Apps", "head": "alice" }]),
        json!([{ "id": "app", "label": "App", "node": "https://host.example", "plan": plan() }]),
    );
    let two = org(department.clone(), team.clone());
    assert_eq!(said(&two, &org(json!([]), team)), ["remove department app"]);
    assert_eq!(said(&two, &org(department, json!([]))), ["remove team app"]);
}

/// Beside many other changes the one that comes is named as the one that goes is, so that it does not read as a removal.
#[test]
fn a_unit_that_turns_is_named_on_both_sides_among_many_other_changes() {
    let [department, team] = both();
    for (from, to, sides) in [
        (
            &team,
            &department,
            [
                "remove team app, which is a department now",
                "add department app (\"App\") to unit dev, which was a team",
            ],
        ),
        (
            &department,
            &team,
            [
                "remove department app, which is a team now",
                "add team app (\"Mobile\") to unit ops, which was a department",
            ],
        ),
    ] {
        let mut many = to.clone();
        for n in 0..9 {
            let unit = json!({ "id": format!("u-{n}"), "label": "U" });
            many["units"].as_array_mut().unwrap().insert(0, unit);
        }
        let prompt = describe(Some(&read(from)), &read(&many));
        assert!(prompt.contains("other changes: department"), "{prompt}");
        for side in sides {
            assert!(prompt.contains(side), "{side} is not named: {prompt}");
        }
    }
}
