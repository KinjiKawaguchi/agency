//! Whether two versions differ in something no words cover. The definition is read as it is written (its JSON), what
//! the words cover is taken out, and what is left is compared: a field added to the definition is in what is left until
//! it has words and is taken out here, so it is never left unsaid.
use agency_proto::OrgDefinition;
use serde_json::{Map, Value};

/// The fields of a definition that the words cover whole, and those every version differs in.
const COVERED: [&str; 14] = [
    "version",
    "prev",
    "at",
    "label",
    "people",
    "departments",
    "teams",
    "revoked",
    "kpis",
    "seats",
    "externals",
    "shape",
    "head",
    "agents",
];
const COVERED_OF_ROOT: [&str; 7] = [
    "account",
    "publicKey",
    "recovery",
    "pending",
    "sequencer",
    "delegations",
    "agentDelegations",
];
const COVERED_OF_A_UNIT: [&str; 6] = [
    "label",
    "parent",
    "head",
    "weeklyBudgetUsd",
    "targets",
    "addedBy",
];
const COVERED_OF_A_TEAM: [&str; 5] = [
    "node",
    "owner",
    "participants",
    "practices",
    "workingSettings",
];
const COVERED_OF_A_NODE: [&str; 2] = ["label", "runtime"];
// An object inside one of these that the words read field by field is covered the same way, so that a field added to
// it is left too.
const COVERED_OF_TALK: [&str; 1] = ["custody"];
const COVERED_OF_PROOF: [&str; 2] = ["mode", "keys"];
const COVERED_OF_FUNDING: [&str; 2] = ["sevenDayThreshold", "readers"];

fn without(object: &mut Map<String, Value>, keys: &[&str]) {
    for key in keys {
        object.remove(*key);
    }
}

/// Takes `keys` out of the object at `name`, and the object with them when nothing is left of it, so that one with only
/// covered fields is the same as none.
fn without_inside(object: &mut Map<String, Value>, name: &str, keys: &[&str]) {
    let Some(inner) = object.get_mut(name).and_then(Value::as_object_mut) else {
        return;
    };
    without(inner, keys);
    if inner.is_empty() {
        object.remove(name);
    }
}

/// The entries of the list at `key`, taken out of `object`, by the value each has at `id`.
fn take_by(object: &mut Map<String, Value>, key: &str, id: &str) -> Map<String, Value> {
    let Some(Value::Array(entries)) = object.remove(key) else {
        return Map::new();
    };
    entries
        .into_iter()
        .filter_map(|entry| Some((entry.get(id)?.as_str()?.to_owned(), entry)))
        .collect()
}

/// What is left of two units with the same id. A unit that gains or loses its team is said as a department and a team,
/// one removed and one added, with what it was and is beside them.
fn left_of_units(mut before: Value, mut after: Value) -> [Value; 2] {
    let has_team = [&before, &after].map(|unit| unit.get("team").is_some());
    let has_both_teams = has_team == [true, true];
    for unit in [&mut before, &mut after] {
        let Some(unit) = unit.as_object_mut() else {
            continue;
        };
        without(unit, &COVERED_OF_A_UNIT);
        // A plan is said as a team's. Every node refuses one of a unit that is no team.
        if has_team != [false, false] {
            unit.remove("plan");
        }
        if !has_both_teams {
            unit.remove("team");
        } else if let Some(team) = unit.get_mut("team").and_then(Value::as_object_mut) {
            without(team, &COVERED_OF_A_TEAM);
            without_inside(team, "talk", &COVERED_OF_TALK);
        }
    }
    [before, after]
}

fn left_of_nodes(mut before: Value, mut after: Value) -> [Value; 2] {
    for node in [&mut before, &mut after] {
        let Some(node) = node.as_object_mut() else {
            continue;
        };
        without(node, &COVERED_OF_A_NODE);
        without_inside(node, "funding", &COVERED_OF_FUNDING);
        without_inside(node, "proof", &COVERED_OF_PROOF);
    }
    [before, after]
}

/// Whether an entry that both versions have differs in what is left of it. One that is added or removed is named.
fn differs(
    before: &Map<String, Value>,
    after: &Map<String, Value>,
    left: fn(Value, Value) -> [Value; 2],
) -> bool {
    before.iter().any(|(id, was)| {
        after.get(id).is_some_and(|now| {
            let [was, now] = left(was.clone(), now.clone());
            was != now
        })
    })
}

/// Whether `after` differs from `before` in something no words cover; `true` too when either cannot be read as JSON.
pub(super) fn is_left_unsaid(before: &OrgDefinition, after: &OrgDefinition) -> bool {
    let read = |definition| match serde_json::to_value(definition) {
        Ok(Value::Object(object)) => Some(object),
        _ => None,
    };
    let (Some(before), Some(after)) = (read(before), read(after)) else {
        return true;
    };
    differs_beside_the_words(before, after)
}

/// `is_left_unsaid` of two definitions as they are written.
fn differs_beside_the_words(mut before: Map<String, Value>, mut after: Map<String, Value>) -> bool {
    let mut units = Vec::new();
    let mut nodes = Vec::new();
    for definition in [&mut before, &mut after] {
        without(definition, &COVERED);
        definition.remove("retiredAgents");
        if let Some(root) = definition.get_mut("root").and_then(Value::as_object_mut) {
            without(root, &COVERED_OF_ROOT);
        }
        units.push(take_by(definition, "units", "id"));
        nodes.push(take_by(definition, "nodes", "origin"));
    }
    before != after
        || differs(&units[0], &units[1], left_of_units)
        || differs(&nodes[0], &nodes[1], left_of_nodes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn definition() -> Value {
        json!({
            "org": "acme",
            "root": { "account": "alice" },
            "units": [{ "id": "dev", "label": "Dev", "team": { "node": "https://host.example", "talk": {} } }],
            "nodes": [{ "origin": "https://host.example", "label": "Host", "funding": {}, "proof": {} }],
        })
    }

    fn differs(before: &Value, after: &Value) -> bool {
        let object = |value: &Value| value.as_object().cloned().unwrap();
        differs_beside_the_words(object(before), object(after))
    }

    /// A field that has no words yet, wherever a later release puts it.
    #[test]
    fn a_field_with_no_words_is_left_unsaid_at_every_depth() {
        let base = definition();
        assert!(!differs(&base, &base));
        for at in [
            "",
            "/root",
            "/units/0",
            "/units/0/team",
            "/units/0/team/talk",
            "/nodes/0",
            "/nodes/0/proof",
            "/nodes/0/funding",
        ] {
            let mut after = base.clone();
            let object = after
                .pointer_mut(at)
                .and_then(Value::as_object_mut)
                .unwrap();
            object.insert("later".to_owned(), json!(1));
            assert!(differs(&base, &after), "set at {at}");
            assert!(differs(&after, &base), "taken back at {at}");
        }
    }

    /// Every node refuses a plan of a unit that is no team, and no words say one.
    #[test]
    fn a_plan_is_left_unsaid_only_of_a_unit_that_is_no_team_in_either_version() {
        let unit = |has_team: bool, usd: u32| {
            let mut all = definition();
            if !has_team {
                all["units"][0].as_object_mut().unwrap().remove("team");
            }
            all["units"][0]["plan"] = json!({ "weeklyBudgetUsd": usd });
            all
        };
        for (was, is) in [(false, false), (false, true), (true, false), (true, true)] {
            let is_left = differs(&unit(was, 1), &unit(is, 2));
            assert_eq!(is_left, !was && !is, "a team before: {was}, after: {is}");
        }
    }

    #[test]
    fn what_the_words_cover_is_not_left_unsaid() {
        let base = definition();
        let mut after = base.clone();
        after["units"][0]["label"] = json!("Development");
        after["units"][0]["team"]["node"] = json!("https://other.example");
        after["nodes"][0]["funding"] = json!({ "sevenDayThreshold": 90 });
        after["root"]["account"] = json!("bob");
        assert!(!differs(&base, &after));
    }
}
