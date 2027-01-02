//! Every field of an org's definition has words of its own when a version changes it beside another change. The names
//! of the fields are those each type lists when it refuses one it does not know, so a field added later fails here
//! until it has a case, and its words.
use super::{describe, every_change, every_change_leading_first, UNNAMED_WORDS};
use agency_proto::agent_unit_keys::AgentDelegation;
use agency_proto::org::Root;
use agency_proto::org_nodes::{NodeFundingRules, NodeProof, NodeProofMode, OrgNode};
use agency_proto::org_units::{OrgUnit, UnitTeam};
use agency_proto::{AccountKey, OrgDefinition};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

/// One change of the field at `name` under `at` (a JSON pointer into the definition): its two values, `null` for left
/// out. `None` for a field that is not changed on its own, with why beside it.
pub(super) type Cases = fn(&str) -> Option<[Value; 2]>;

fn fields_of<T: DeserializeOwned>() -> Vec<String> {
    let error = serde_json::from_value::<T>(json!({ "noSuchField": 1 }))
        .err()
        .expect("a field the type does not have is refused")
        .to_string();
    let (_, listed) = error.split_once("expected").expect(&error);
    listed
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

pub(super) fn key(seed: u8) -> Value {
    json!(AccountKey::from_seed([seed; 32]).public())
}

pub(super) fn delegation() -> Value {
    json!({ "unit": "dev", "agent": "scout", "publicKey": key(6), "units": [], "agents": [], "externals": [],
        "weeklyBudgetCeilingUsd": 0 })
}

/// An org written in units: team `dev` with a unit `qa` below it, the agent `scout`, a node, and a key of `dev` for
/// scout.
pub(super) fn definition() -> Value {
    json!({
        "org": "acme", "label": "Acme", "version": 1, "prev": null, "at": "2026-11-24T12:00:00Z",
        "root": { "account": "alice", "publicKey": key(1), "sequencer": key(2), "agentDelegations": [delegation()] },
        "people": [{ "id": "alice", "label": "Alice", "account": "alice", "publicKey": key(1), "role": "member" }],
        "shape": 2,
        "units": [
            { "id": "dev", "label": "Dev", "team": { "node": "https://host.example" } },
            { "id": "qa", "label": "QA", "parent": "dev" },
        ],
        "agents": [{ "id": "scout", "label": "Scout", "unit": "dev" }],
        "nodes": [{ "origin": "https://host.example", "label": "Host" }],
    })
}

pub(super) fn set(definition: &mut Value, at: &str, field: &str, value: &Value) {
    let object = definition
        .pointer_mut(at)
        .and_then(Value::as_object_mut)
        .unwrap_or_else(|| panic!("no object at {at}"));
    if value.is_null() {
        object.remove(field);
    } else {
        object.insert(field.to_owned(), value.clone());
    }
}

pub(super) fn read(definition: &Value) -> OrgDefinition {
    serde_json::from_value(definition.clone()).unwrap_or_else(|error| panic!("{error}"))
}

/// What goes wrong when the field changes, one way or the other, in a version that renames the org too.
fn unsaid(base: &Value, at: &str, field: &str, [old, new]: &[Value; 2]) -> Vec<String> {
    let mut found = vec![];
    for (way, was, is) in [("set", old, new), ("taken back", new, old)] {
        let mut before = base.clone();
        set(&mut before, at, field, was);
        let mut after = before.clone();
        set(&mut after, at, field, is);
        let changed = read(&after);
        assert!(
            !every_change(&read(&before), &changed).is_empty(),
            "{at}/{field} did not change: the case tests nothing"
        );
        set(&mut after, "", "label", &json!("Acme Two"));
        let said = every_change(&read(&before), &read(&after));
        let prompt = describe(Some(&read(&before)), &read(&after));
        let is_named = said.len() > 1 && !said.iter().any(|one| one == UNNAMED_WORDS);
        if !is_named || prompt == "acme: rename the org from \"Acme\" to \"Acme Two\"" {
            found.push(format!("{at}/{field} ({way}): {said:?}"));
        }
    }
    found
}

/// Fields that one sentence says together: of two in a group, one does not show beside the other. A field in no group shows beside each other field.
pub(super) type Together = &'static [&'static [&'static str]];

/// The fields of the object at `at` that another change of the same object hides: changed beside each other field,
/// what is said is what is said of the other field alone.
fn hidden_beside(
    base: &Value,
    at: &str,
    together: Together,
    cases: &[(String, [Value; 2])],
) -> Vec<String> {
    let mut found = vec![];
    for (field, [old, new]) in cases {
        let is_apart = |other: &str| {
            !together
                .iter()
                .any(|group| group.contains(&field.as_str()) && group.contains(&other))
        };
        for (other, [was, is]) in cases
            .iter()
            .filter(|(other, _)| other != field && is_apart(other))
        {
            let mut before = base.clone();
            set(&mut before, at, field, old);
            set(&mut before, at, other, was);
            let mut beside = before.clone();
            set(&mut beside, at, other, is);
            let mut both = beside.clone();
            set(&mut both, at, field, new);
            let before = read(&before);
            if every_change(&before, &read(&beside)) == every_change(&before, &read(&both)) {
                found.push(format!("{at}/{field} is hidden beside {other}"));
            }
        }
    }
    found
}

/// Each field of `T` but `not_alone`, with the two values `cases` gives it.
pub(super) fn cases_of<T: DeserializeOwned>(
    at: &str,
    not_alone: &[&str],
    cases: Cases,
) -> Vec<(String, [Value; 2])> {
    let fields = fields_of::<T>();
    assert!(fields.len() >= not_alone.len(), "{fields:?}");
    fields
        .into_iter()
        .filter(|field| !not_alone.contains(&field.as_str()))
        .map(|field| {
            let values = cases(&field)
                .unwrap_or_else(|| panic!("{at}/{field} has no case here: add one, and its words"));
            (field, values)
        })
        .collect()
}

/// Every field of the object at `at` in `base` is said: alone, and beside a change of any field not said with it.
pub(super) fn check_on<T: DeserializeOwned>(
    base: &Value,
    at: &str,
    not_alone: &[&str],
    together: Together,
    cases: Cases,
) {
    let cases = cases_of::<T>(at, not_alone, cases);
    let mut found: Vec<String> = cases
        .iter()
        .flat_map(|(field, values)| unsaid(base, at, field, values))
        .collect();
    found.extend(hidden_beside(base, at, together, &cases));
    assert!(found.is_empty(), "left unsaid:\n{}", found.join("\n"));
}

fn check<T: DeserializeOwned>(at: &str, not_alone: &[&str], cases: Cases) {
    check_on::<T>(&definition(), at, not_alone, &[], cases);
}

#[test]
fn every_field_of_the_root_is_said() {
    check::<Root>("/root", &[], |field| {
        Some(match field {
            "account" => [json!("alice"), json!("bob")],
            "publicKey" => [key(1), key(5)],
            "recovery" => [Value::Null, key(5)],
            "pending" => [Value::Null, json!({ "publicKey": key(5) })],
            "sequencer" => [key(2), key(5)],
            "delegations" => [
                Value::Null,
                json!([{ "unit": "qa", "account": "bob", "publicKey": key(7), "units": 3, "agents": 3 }]),
            ],
            "agentDelegations" => [Value::Null, json!([delegation()])],
            _ => return None,
        })
    });
}

#[test]
fn every_field_of_the_definition_is_said() {
    // Where a version is in the chain; the label the other change uses; the root, with a test of its own; and the
    // shape before units.
    let not_alone = [
        "org",
        "version",
        "prev",
        "at",
        "label",
        "root",
        "departments",
        "teams",
        "shape",
    ];
    check::<OrgDefinition>("", &not_alone, |field| {
        let person = |label: &str| json!([{ "id": "alice", "label": label, "account": "alice", "publicKey": key(1), "role": "member" }]);
        Some(match field {
            "people" => [person("Alice"), person("Alicia")],
            "revoked" => [json!([]), json!([key(7)])],
            "kpis" => [
                Value::Null,
                json!([{ "id": "speed", "label": "Speed", "kind": "product", "unit": "count", "goodWhen": "higher" }]),
            ],
            "seats" => [
                Value::Null,
                json!([{ "id": "designer", "label": "Designer" }]),
            ],
            "externals" => [
                Value::Null,
                json!([{ "id": "vendor", "label": "Vendor", "relays": ["alice"] }]),
            ],
            "head" => [Value::Null, json!("scout")],
            "units" => [
                definition()["units"].clone(),
                json!([{ "id": "dev", "label": "Dev" }]),
            ],
            "agents" => [
                json!([{ "id": "scout", "label": "Scout", "unit": "dev" }]),
                json!([{ "id": "scout", "label": "Scouts", "unit": "dev" }]),
            ],
            "retiredAgents" => [Value::Null, json!(["worker"])],
            "nodes" => [
                Value::Null,
                json!([{ "origin": "https://host.example", "label": "Host" }]),
            ],
            _ => return None,
        })
    });
}

#[test]
fn every_field_of_a_unit_is_said() {
    check::<OrgUnit>("/units/0", &["id"], |field| {
        Some(match field {
            "label" => [json!("Dev"), json!("Development")],
            "parent" => [Value::Null, json!("ops")],
            "head" => [Value::Null, json!("scout")],
            "team" => [team(), Value::Null],
            "addedBy" => [Value::Null, json!("scout")],
            "plan" => [Value::Null, plan(10)],
            "weeklyBudgetUsd" => [Value::Null, json!(10)],
            "targets" => [
                Value::Null,
                json!([{ "kpi": "speed", "value": "3", "by": "2026-12-31" }]),
            ],
            _ => return None,
        })
    });
}

fn team() -> Value {
    json!({ "node": "https://host.example" })
}

/// The same of a unit that becomes a team beside the other change, and a plan that goes with the team.
#[test]
fn every_field_of_a_unit_that_becomes_a_team_is_said() {
    fn case(field: &str) -> Option<[Value; 2]> {
        Some(match field {
            "label" => [json!("Dev"), json!("Development")],
            "parent" => [json!("ops"), json!("qa")],
            "head" => [json!("scout"), json!("alice")],
            "team" => [Value::Null, team()],
            "addedBy" => [json!("scout"), Value::Null],
            "plan" => [plan(10), plan(20)],
            "weeklyBudgetUsd" => [json!(10), json!(20)],
            "targets" => [
                json!([{ "kpi": "speed", "value": "3", "by": "2026-12-31" }]),
                Value::Null,
            ],
            _ => return None,
        })
    }
    check::<OrgUnit>("/units/0", &["id"], case);
}

fn plan(usd: u32) -> Value {
    json!({ "allocation": { "newFeature": 100, "improvement": 0, "maintenance": 0, "debt": 0, "incident": 0 },
        "weeklyBudgetUsd": usd })
}

#[test]
fn every_field_of_a_team_is_said() {
    check::<UnitTeam>("/units/0/team", &[], |field| {
        Some(match field {
            "node" => [
                json!("https://host.example"),
                json!("https://other.example"),
            ],
            "talk" => [Value::Null, json!({ "custody": ["hardware", "browser"] })],
            "owner" => [Value::Null, json!("alice")],
            "participants" => [Value::Null, json!({ "scout": "scout" })],
            "practices" => [Value::Null, json!("Write tests first.")],
            "workingSettings" => [Value::Null, json!({ "working_hours": { "from": 9 } })],
            _ => return None,
        })
    });
}

#[test]
fn every_term_of_an_agents_key_is_said() {
    // Which unit and which agent a key is for is what it is, so another one is another key.
    check::<AgentDelegation>("/root/agentDelegations/0", &["unit", "agent"], |field| {
        Some(match field {
            "publicKey" => [key(6), key(8)],
            "under" => [Value::Null, json!("qa")],
            "wholeSubtree" => [Value::Null, json!(true)],
            "units" => [json!([]), json!(["qa"])],
            "agents" => [json!([]), json!(["scout"])],
            "externals" => [json!([]), json!(["vendor"])],
            "until" => [Value::Null, json!("2027-01-01T00:00:00Z")],
            "weeklyBudgetCeilingUsd" => [json!(0), json!(10)],
            "perHour" | "perDay" | "removalsPerVersion" | "removalsPerHour" => {
                [Value::Null, json!(3)]
            }
            _ => return None,
        })
    });
}

#[test]
fn every_field_of_a_node_is_said() {
    check::<OrgNode>("/nodes/0", &["origin"], |field| {
        let proof = NodeProof::new(
            NodeProofMode::Warn,
            vec![AccountKey::from_seed([9; 32]).public()],
        );
        Some(match field {
            "label" => [json!("Host"), json!("Server")],
            "runtime" => [Value::Null, json!("acme-runtime")],
            "funding" => [Value::Null, json!({ "sevenDayThreshold": 90 })],
            "proof" => [Value::Null, json!(proof)],
            _ => return None,
        })
    });
}

#[test]
fn every_field_of_a_nodes_funding_is_said() {
    let fields = fields_of::<NodeFundingRules>();
    let mut base = definition();
    set(&mut base, "/nodes/0", "funding", &json!({}));
    let found: Vec<String> = fields
        .iter()
        .flat_map(|field| {
            let values = match field.as_str() {
                "sevenDayThreshold" => [Value::Null, json!(90)],
                "readers" => [Value::Null, json!([{ "member": "alice", "key": "a-key" }])],
                other => panic!("funding.{other} has no case here: add one, and its words"),
            };
            unsaid(&base, "/nodes/0/funding", field, &values)
        })
        .collect();
    assert!(found.is_empty(), "left unsaid:\n{}", found.join("\n"));
}

fn set_a_key(mut base: Value) -> (OrgDefinition, OrgDefinition) {
    set(&mut base, "/root", "agentDelegations", &Value::Null);
    let before = read(&base);
    set(
        &mut base,
        "/root",
        "agentDelegations",
        &json!([delegation()]),
    );
    (before, read(&base))
}

#[test]
fn a_key_for_an_agent_is_said_with_its_code_and_reach() {
    let (before, after) = set_a_key(definition());
    let code = AccountKey::from_seed([6; 32]).public().pairing_code();
    assert_eq!(
        every_change(&before, &after),
        [format!(
            "set a key of unit dev for agent scout (pairing code {code}, reaching nothing below the unit, no external parties, weekly budgets up to 0 USD, with no end, no limits on versions or removals)"
        )]
    );
    let gone = every_change(&after, &before);
    assert_eq!(gone, ["remove the key of unit dev for agent scout"]);
}

/// A version whose only change is one of these: a key's reach widened or narrowed, or who writes to a team.
#[test]
fn a_keys_reach_widened_or_narrowed_and_who_writes_to_a_team_are_said() {
    let narrow = definition();
    let mut wide = narrow.clone();
    let reach = json!({ "units": ["qa"], "agents": ["scout"] });
    for (field, value) in reach.as_object().unwrap() {
        set(&mut wide, "/root/agentDelegations/0", field, value);
    }
    let key = "change the key of unit dev for agent scout: reaching";
    assert_eq!(
        every_change(&read(&narrow), &read(&wide)),
        [format!("{key} units qa, agents scout")]
    );
    assert_eq!(
        every_change(&read(&wide), &read(&narrow)),
        [format!("{key} nothing below the unit")]
    );
    let mut written = narrow.clone();
    let talk = json!({ "custody": ["hardware", "browser"] });
    set(&mut written, "/units/0/team", "talk", &talk);
    assert_eq!(
        describe(Some(&read(&narrow)), &read(&written)),
        "acme: let browsers write to the agents of team dev"
    );
}

#[test]
fn what_leads_is_named_however_many_other_changes_stand_beside_it() {
    let mut base = definition();
    let seats = |label: &str| {
        let all: Vec<Value> = (0..9)
            .map(|n| json!({ "id": format!("seat-{n}"), "label": format!("{label} {n}") }))
            .collect();
        json!(all)
    };
    set(&mut base, "", "seats", &seats("Seat"));
    set(&mut base, "", "revoked", &json!([]));
    set(&mut base, "/root", "agentDelegations", &Value::Null);
    let before = read(&base);
    set(&mut base, "", "seats", &seats("Chair"));
    set(&mut base, "", "revoked", &json!([key(7)]));
    set(&mut base, "/units/1", "weeklyBudgetUsd", &json!(10));
    set(
        &mut base,
        "/root",
        "agentDelegations",
        &json!([delegation()]),
    );
    let said = describe(Some(&before), &read(&base));
    let at = |words: &str| {
        said.find(words)
            .unwrap_or_else(|| panic!("{words} is not named: {said}"))
    };
    assert!(at("revoke 1 key(s)") < at("set a key of unit dev for agent scout"));
    assert!(
        at("set a key of unit dev for agent scout")
            < at("set a weekly budget of 10 USD for unit qa")
    );
    assert!(
        at("set a weekly budget of 10 USD for unit qa")
            < at("rename seat seat-0 from \"Seat 0\" to \"Chair 0\"")
    );
    assert!(said.contains("and 5 other changes: seat"), "{said}");
    // The list of a held version's changes is in the same order, with none counted.
    let listed: Vec<String> = every_change_leading_first(&before, &read(&base))
        .into_iter()
        .map(|(words, _)| words)
        .collect();
    assert_eq!(listed.len(), 12, "{listed:?}");
    assert_eq!(listed[0], "revoke 1 key(s)");
    assert!(
        listed[1].starts_with("set a key of unit dev for agent scout"),
        "{listed:?}"
    );
    assert_eq!(listed[2], "set a weekly budget of 10 USD for unit qa");
}

#[test]
fn what_no_words_name_is_said_beside_another_change_and_first() {
    let mut base = definition();
    let before = read(&base);
    // Another org's id is in no words: no version changes it, and nothing else is left that has none.
    set(&mut base, "", "org", &json!("other"));
    set(&mut base, "", "label", &json!("Acme Two"));
    let after = read(&base);
    assert_eq!(
        every_change(&before, &after),
        [
            "rename the org from \"Acme\" to \"Acme Two\"",
            UNNAMED_WORDS
        ]
    );
    assert_eq!(
        describe(Some(&before), &after),
        "other: change something this prompt does not name, rename the org from \"Acme\" to \"Acme Two\""
    );
}
