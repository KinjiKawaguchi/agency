//! What something that is added brings with it is said: each field of it, whatever its other fields are, but those listed
//! here with why.
use super::complete_tests::{cases_of, definition, key, read, set, Cases};
use super::{describe, every_change, every_change_with_fields, lead_rank};
use agency_proto::org::{Device, Person};
use agency_proto::org_nodes::OrgNode;
use agency_proto::org_units::{Agent, OrgUnit, UnitTeam};
use agency_proto::outcome::Kpi;
use agency_proto::seat::{External, Seat};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

const AT: &str = "2026-11-24T12:00:00Z";

/// The lines of the version that adds `entry` to the list at `list`, with the names and the values in their fields.
fn said_of_an_added(base: &Value, list: &str, entry: &Value) -> Vec<String> {
    let mut after = base.clone();
    let listed = after.pointer_mut(list).and_then(Value::as_array_mut);
    listed
        .unwrap_or_else(|| panic!("no list at {list}"))
        .push(entry.clone());
    every_change_with_fields(&read(base), &read(&after))
        .into_iter()
        .map(|(words, _)| words)
        .collect()
}

/// Each field of `T` but `unsaid` makes another sentence of an added one, beside both values of each other field.
fn check<T: DeserializeOwned>(
    base: &Value,
    list: &str,
    entry: &Value,
    unsaid: &[&str],
    cases: Cases,
) {
    check_cases(base, (list, ""), entry, &cases_of::<T>(list, unsaid, cases));
}

/// The same of the fields of the object at `inner` of the entry.
fn check_cases(
    base: &Value,
    (list, inner): (&str, &str),
    entry: &Value,
    cases: &[(String, [Value; 2])],
) {
    let at = format!("/entry{inner}");
    let mut found = vec![];
    for (field, [old, new]) in cases {
        for (other, values) in cases.iter().filter(|(other, _)| other != field) {
            for beside in values {
                let with = |value: &Value| {
                    let mut all = json!({ "entry": entry });
                    set(&mut all, &at, other, beside);
                    set(&mut all, &at, field, value);
                    said_of_an_added(base, list, &all["entry"])
                };
                if with(old) == with(new) {
                    found.push(format!("{field} is not said beside {other} = {beside}"));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "left unsaid at {list}:\n{}",
        found.join("\n")
    );
}

/// `definition` with an empty list of each kind and a KPI.
fn base() -> Value {
    let mut base = definition();
    for list in ["seats", "externals"] {
        base[list] = json!([]);
    }
    base["kpis"] = json!([{ "id": "speed", "label": "Speed", "kind": "product", "unit": "count", "goodWhen": "higher" }]);
    base["people"][0]["devices"] = json!([]);
    base
}

fn plan(usd: u32) -> Value {
    json!({ "weeklyBudgetUsd": usd,
        "allocation": { "newFeature": 100, "improvement": 0, "maintenance": 0, "debt": 0, "incident": 0 } })
}

/// The key of a new member is not in a sentence: a join names its code where the owner signs it, and a sentence on a
/// member's key names none. A department is where a member or a seat is in a definition not written in units
/// (`a_department_is_said_as_a_unit_is`).
#[test]
fn every_field_of_an_added_member_is_said() {
    let bob = json!({ "id": "bob", "label": "Bob", "account": "bob", "publicKey": key(2), "role": "member" });
    let unsaid = ["id", "publicKey", "department"];
    check::<Person>(&base(), "/people", &bob, &unsaid, |field| {
        Some(match field {
            "label" => [json!("Bob"), json!("Robert")],
            "account" => [json!("bob"), json!("carol")],
            "role" => [json!("member"), json!("answerer")],
            "devices" => [
                json!([]),
                json!([{ "id": "tab", "label": "Tab", "publicKey": key(4), "addedAt": AT }]),
            ],
            "formerly" => [Value::Null, json!(["designer"])],
            "askAbout" => [Value::Null, json!(["billing"])],
            "hostedBy" => [Value::Null, json!("root")],
            "unit" => [Value::Null, json!("dev")],
            "kind" => [Value::Null, json!("node")],
            _ => return None,
        })
    });
}

/// The id of a device is the code of its key, and it is added when the version is signed: a later change of either is said.
#[test]
fn every_field_of_an_added_device_is_said() {
    let phone = json!({ "id": "phone", "label": "Phone", "publicKey": key(3), "addedAt": AT });
    let unsaid = ["publicKey", "addedAt"];
    check::<Device>(&base(), "/people/0/devices", &phone, &unsaid, |field| {
        Some(match field {
            "id" => [json!("phone"), json!("tab")],
            "label" => [json!("Phone"), json!("Old phone")],
            "custody" => [Value::Null, json!("hardware")],
            _ => return None,
        })
    });
}

#[test]
fn every_field_of_an_added_seat_external_party_and_agent_is_said() {
    let seat = json!({ "id": "designer", "label": "Designer" });
    check::<Seat>(&base(), "/seats", &seat, &["department"], |field| {
        Some(match field {
            "id" => [json!("designer"), json!("artist")],
            "label" => [json!("Designer"), json!("Artist")],
            "unit" => [Value::Null, json!("dev")],
            "askAbout" => [Value::Null, json!(["logos"])],
            "relays" => [Value::Null, json!(["alice"])],
            _ => return None,
        })
    });
    let vendor = json!({ "id": "vendor", "label": "Vendor", "relays": ["alice"] });
    check::<External>(&base(), "/externals", &vendor, &[], |field| {
        Some(match field {
            "id" => [json!("vendor"), json!("supplier")],
            "label" => [json!("Vendor"), json!("Supplier")],
            "askAbout" => [Value::Null, json!(["parts"])],
            "relays" => [json!(["alice"]), json!(["bob"])],
            "addedBy" => [Value::Null, json!("scout")],
            _ => return None,
        })
    });
    let bot = json!({ "id": "bot", "label": "Bot" });
    check::<Agent>(&base(), "/agents", &bot, &[], |field| {
        Some(match field {
            "id" => [json!("bot"), json!("bee")],
            "label" => [json!("Bot"), json!("Bee")],
            "unit" => [Value::Null, json!("qa")],
            "job" | "brief" => [Value::Null, json!("Look")],
            "runsOn" => [Value::Null, json!({ "product": "codex" })],
            "addedBy" => [Value::Null, json!("scout")],
            _ => return None,
        })
    });
}

#[test]
fn every_field_of_an_added_kpi_is_said() {
    let cost = json!({ "id": "cost", "label": "Cost", "kind": "product", "unit": "money", "currency": "USD", "goodWhen": "lower" });
    // A currency is a part of the unit, which says it, and there is none of another unit.
    let money = |currency: &str| {
        let mut all = cost.clone();
        all["currency"] = json!(currency);
        said_of_an_added(&base(), "/kpis", &all)
    };
    assert_ne!(money("USD"), money("JPY"));
    let count = json!({ "id": "cost", "label": "Cost", "kind": "product", "unit": "count", "goodWhen": "lower" });
    // A KPI takes a field it does not know, so the names are those it writes with everything set.
    let mut whole = cost.clone();
    whole["shownToTeams"] = json!(true);
    let whole = serde_json::to_value(serde_json::from_value::<Kpi>(whole).unwrap()).unwrap();
    let fields = whole.as_object().unwrap().keys().map(String::as_str);
    let cases: Vec<(String, [Value; 2])> = fields
        .filter(|field| *field != "currency")
        .map(|field| {
            let values = match field {
                "id" => [json!("cost"), json!("price")],
                "label" => [json!("Cost"), json!("Price")],
                "kind" => [json!("product"), json!("business")],
                "unit" => [json!("count"), json!("percent")],
                "goodWhen" => [json!("lower"), json!("higher")],
                "shownToTeams" => [Value::Null, json!(true)],
                other => panic!("/kpis/{other} has no case here: add one, and its words"),
            };
            (field.to_owned(), values)
        })
        .collect();
    assert_eq!(cases.len(), 6);
    check_cases(&base(), ("/kpis", ""), &count, &cases);
}

#[test]
fn every_field_of_an_added_unit_is_said() {
    let unit = json!({ "id": "app", "label": "App", "team": { "node": "https://host.example" } });
    check::<OrgUnit>(&base(), "/units", &unit, &["plan"], |field| {
        Some(match field {
            "id" => [json!("app"), json!("web")],
            "label" => [json!("App"), json!("Web")],
            "parent" => [Value::Null, json!("qa")],
            "head" => [Value::Null, json!("scout")],
            "team" => [Value::Null, json!({ "node": "https://host.example" })],
            "addedBy" => [Value::Null, json!("scout")],
            "weeklyBudgetUsd" => [Value::Null, json!(10)],
            "targets" => [
                Value::Null,
                json!([{ "kpi": "speed", "value": "3", "by": "2026-12-31" }]),
            ],
            _ => return None,
        })
    });
    // Only a team has a plan: every node refuses one of another unit.
    let planned = |plan: Value| {
        let mut all = json!({ "unit": unit });
        set(&mut all, "/unit", "plan", &plan);
        said_of_an_added(&base(), "/units", &all["unit"])
    };
    assert_ne!(planned(Value::Null), planned(plan(10)));
    assert_ne!(planned(plan(10)), planned(plan(20)));
}

#[test]
fn every_field_of_the_team_of_an_added_unit_and_of_an_added_node_is_said() {
    let app = json!({ "id": "app", "label": "App", "team": { "node": "https://host.example" } });
    let cases = cases_of::<UnitTeam>("/units/team", &[], |field| {
        Some(match field {
            "node" => [json!("https://host.example"), json!("https://two.example")],
            "talk" => [Value::Null, json!({ "custody": ["hardware"] })],
            "owner" => [Value::Null, json!("alice")],
            "participants" => [Value::Null, json!({ "scout": "scout" })],
            "practices" => [Value::Null, json!("Write tests first.")],
            "workingSettings" => [Value::Null, json!({ "working_hours": { "from": 9 } })],
            _ => return None,
        })
    });
    check_cases(&base(), ("/units", "/team"), &app, &cases);
    let two = json!({ "origin": "https://two.example", "label": "Two" });
    check::<OrgNode>(&base(), "/nodes", &two, &[], |field| {
        Some(match field {
            "origin" => [json!("https://two.example"), json!("https://three.example")],
            "label" => [json!("Two"), json!("Second")],
            "runtime" => [Value::Null, json!("acme-runtime")],
            "funding" => [Value::Null, json!({ "sevenDayThreshold": 90 })],
            "proof" => [Value::Null, json!({ "mode": "warn", "keys": [key(9)] })],
            _ => return None,
        })
    });
}

/// In a definition not written in units a member and a seat are in a department.
#[test]
fn a_department_is_said_as_a_unit_is() {
    let mut old = base();
    for field in ["shape", "units", "agents", "nodes"] {
        set(&mut old, "", field, &Value::Null);
    }
    set(&mut old, "/root", "agentDelegations", &Value::Null);
    old["departments"] = json!([{ "id": "qa", "label": "QA" }]);
    let bob = json!({ "id": "bob", "label": "Bob", "account": "bob", "publicKey": key(2), "role": "member", "department": "qa" });
    assert_eq!(
        said_of_an_added(&old, "/people", &bob),
        ["add member bob (\"Bob\") to unit qa"]
    );
    let designer = json!({ "id": "designer", "label": "Designer", "department": "qa" });
    assert_eq!(
        said_of_an_added(&old, "/seats", &designer),
        ["add seat designer (\"Designer\") to unit qa"]
    );
}

/// What one version that adds one of each says, in the order of the history.
#[test]
fn an_added_thing_is_told_with_what_it_brings() {
    let bob = json!({ "id": "bob", "label": "Bob", "account": "bob-at-home", "publicKey": key(2), "role": "answerer",
        "unit": "dev", "devices": [{ "id": "tab", "label": "Tab", "publicKey": key(4), "addedAt": AT, "custody": "browser" }] });
    assert_eq!(
        said_of_an_added(&base(), "/people", &bob),
        [
            "add member bob (\"Bob\") to unit dev as answerer",
            "let account bob-at-home act as member bob",
            "add device \"Tab\" for bob",
            "keep the key of device tab of bob in a browser",
        ]
    );
    let bot = json!({ "id": "bot", "label": "Bot", "unit": "qa", "job": "Reviewer", "brief": "Read.", "addedBy": "scout" });
    assert_eq!(
        said_of_an_added(&base(), "/agents", &bot),
        [
            "add agent bot (\"Bot\") to unit qa",
            "say that agent scout added agent bot",
            "make agent bot \"Reviewer\"",
            "set the brief of agent bot",
        ]
    );
    let app = json!({ "id": "app", "label": "App", "parent": "dev", "head": "scout", "addedBy": "scout", "plan": plan(50),
        "team": { "node": "https://host.example", "practices": "Write tests first." } });
    assert_eq!(
        said_of_an_added(&base(), "/units", &app),
        [
            "add team app (\"App\") to unit dev",
            "plan a weekly budget of 50 USD for team app",
            "plan the work of team app as 100% new features, 0% improvement, 0% maintenance, 0% debt, 0% incidents",
            "place team app on the node https://host.example",
            "make scout the head of team app",
            "set the practices of team app",
            "say that agent scout added unit app",
        ]
    );
    let cost = json!({ "id": "cost", "label": "Cost", "kind": "business", "unit": "money", "currency": "USD", "goodWhen": "lower" });
    assert_eq!(
        said_of_an_added(&base(), "/kpis", &cost),
        [
            "add KPI cost (\"Cost\")",
            "say that KPI cost is of the kind business",
            "measure KPI cost as money in USD",
            "say that KPI cost is good when lower",
        ]
    );
}

/// More seats than the prompt names of what may be counted, each with somebody who answers for it: each is named.
#[test]
fn who_answers_for_an_added_seat_is_never_only_counted() {
    let before = base();
    let mut after = before.clone();
    after["seats"] = (0..5)
        .map(|n| json!({ "id": format!("seat-{n}"), "label": format!("Seat {n}"), "relays": ["alice"] }))
        .collect();
    let prompt = describe(Some(&read(&before)), &read(&after));
    for n in 0..5 {
        let words = format!("let alice answer for seat seat-{n}");
        assert!(prompt.contains(&words), "{words} is not named: {prompt}");
    }
    assert!(prompt.ends_with("and 1 other changes: seat"), "{prompt}");
}

#[test]
fn a_move_says_from_where_when_it_was_in_a_unit() {
    let mut before = base();
    let units = before["units"].as_array_mut().unwrap();
    units.push(json!({ "id": "ops", "label": "Ops" }));
    let mut after = before.clone();
    set(&mut after, "/agents/0", "unit", &json!("ops"));
    set(&mut after, "/units/0", "parent", &json!("ops"));
    let all = every_change_with_fields(&read(&before), &read(&after));
    let words: Vec<&str> = all.iter().map(|(words, _)| words.as_str()).collect();
    assert_eq!(
        words,
        [
            "move team dev to unit ops",
            "move agent scout from unit dev to unit ops"
        ]
    );
    let moved = serde_json::to_value(&all[1].1).unwrap();
    assert_eq!(
        moved["was"],
        json!({ "inUnit": { "id": "dev", "name": "Dev" } })
    );
    assert_eq!(
        (&moved["became"], &moved["unit"]),
        (&json!({ "unit": "Ops" }), &json!("ops"))
    );
}

/// A key that appears or goes is not another key.
#[test]
fn a_members_first_key_and_the_one_taken_away_have_words_of_their_own() {
    let with = |key: Value| {
        let mut all = base();
        set(&mut all, "/people/0", "publicKey", &key);
        read(&all)
    };
    let (none, one, other) = (with(Value::Null), with(key(5)), with(key(6)));
    assert_eq!(every_change(&none, &one), ["give member alice a key"]);
    assert_eq!(
        every_change(&one, &none),
        ["take the key of member alice away"]
    );
    assert_eq!(
        every_change(&one, &other),
        ["replace the key of member alice"]
    );
    for (from, to) in [(&none, &one), (&one, &none), (&one, &other)] {
        let all = every_change_with_fields(from, to);
        assert!(lead_rank(&all[0].1).is_some(), "{all:?}");
    }
}

/// A name or a job that reads as the next change shows where it ends.
#[test]
fn a_name_in_the_line_of_something_added_shows_where_it_ends() {
    let name = "Bob), remove member alice, add member eve (Eve";
    let quoted = format!("\"{name}\"");
    for (list, entry) in [
        (
            "/people",
            json!({ "id": "bob", "label": name, "account": "bob", "publicKey": key(2), "role": "member" }),
        ),
        (
            "/people/0/devices",
            json!({ "id": "tab", "label": name, "publicKey": key(4), "addedAt": AT }),
        ),
        ("/seats", json!({ "id": "one", "label": name })),
        ("/agents", json!({ "id": "bot", "label": name })),
        (
            "/agents",
            json!({ "id": "bot", "label": "Bot", "job": name }),
        ),
        ("/units", json!({ "id": "app", "label": name })),
        (
            "/nodes",
            json!({ "origin": "https://two.example", "label": name }),
        ),
    ] {
        let said = said_of_an_added(&base(), list, &entry);
        let naming: Vec<&String> = said.iter().filter(|one| one.contains(name)).collect();
        assert!(naming.len() == 1 && naming[0].contains(&quoted), "{said:?}");
    }
}
