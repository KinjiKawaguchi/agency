//! What a key is given is said term by term, when it is new as when it changes, and so is every field of a member and
//! of a device: alone, and beside a change of any other.
use super::complete_tests::{cases_of, check_on, definition, delegation, key, read, set};
use super::{describe, every_change};
use agency_proto::agent_unit_keys::AgentDelegation;
use agency_proto::org::{Device, Person};
use agency_proto::org_units::Agent;
use agency_proto::seat::{External, Seat};
use agency_proto::unit_keys::Delegation;
use serde_json::{json, Value};

fn term_values(field: &str) -> Option<[Value; 2]> {
    Some(match field {
        "publicKey" => [key(6), key(8)],
        "under" => [Value::Null, json!("qa")],
        "wholeSubtree" => [Value::Null, json!(true)],
        "units" => [json!([]), json!(["qa"])],
        "agents" => [json!([]), json!(["scout"])],
        "externals" => [json!([]), json!(["vendor"])],
        "until" => [Value::Null, json!("2027-01-01T00:00:00Z")],
        "weeklyBudgetCeilingUsd" => [json!(0), json!(10)],
        "perHour" | "perDay" | "removalsPerVersion" | "removalsPerHour" => [Value::Null, json!(3)],
        _ => return None,
    })
}

/// The words of a version that gives scout the key `delegation` where the version before had none.
fn said_of_a_new_key(delegation: &Value) -> Vec<String> {
    let mut before = definition();
    set(&mut before, "/root", "agentDelegations", &Value::Null);
    let mut after = before.clone();
    set(
        &mut after,
        "/root",
        "agentDelegations",
        &json!([delegation]),
    );
    every_change(&read(&before), &read(&after))
}

/// A new key says each of its terms, whatever its other terms are.
#[test]
fn every_term_of_a_new_key_is_said() {
    let cases = cases_of::<AgentDelegation>("a new key", &["unit", "agent"], term_values);
    let mut found = vec![];
    for (field, [old, new]) in &cases {
        for (other, [was, is]) in cases.iter().filter(|(other, _)| other != field) {
            for beside in [was, is] {
                let with = |value: &Value| {
                    let mut all = json!({ "delegation": delegation() });
                    set(&mut all, "/delegation", other, beside);
                    set(&mut all, "/delegation", field, value);
                    said_of_a_new_key(&all["delegation"])
                };
                if with(old) == with(new) {
                    found.push(format!("{field} is hidden beside {other} = {beside}"));
                }
            }
        }
    }
    assert!(found.is_empty(), "left unsaid:\n{}", found.join("\n"));
}

/// Several kinds of reach in one delegation, and each limit and the end, are each named.
#[test]
fn a_key_with_several_kinds_of_reach_names_each_of_them() {
    let mut whole = json!({ "delegation": delegation() });
    for (field, value) in [
        ("wholeSubtree", json!(true)),
        ("externals", json!(["vendor"])),
        ("perHour", json!(1)),
        ("perDay", json!(9)),
        ("until", json!("2027-01-01T00:00:00Z")),
    ] {
        set(&mut whole, "/delegation", field, &value);
    }
    let said = said_of_a_new_key(&whole["delegation"]).join("; ");
    for words in [
        "reaching the whole subtree",
        "external parties vendor",
        "at most 1 version an hour",
        "at most 9 versions a day",
        "no limit on removals a version",
        "no limit on removals an hour",
        "until 2027-01-01T00:00:00Z",
    ] {
        assert!(said.contains(words), "{words} is not said: {said}");
    }
    let mut listed = json!({ "delegation": delegation() });
    for (field, value) in [
        ("units", json!(["qa"])),
        ("agents", json!(["scout"])),
        ("externals", json!(["vendor"])),
    ] {
        set(&mut listed, "/delegation", field, &value);
    }
    let said = said_of_a_new_key(&listed["delegation"]).join("; ");
    assert!(
        said.contains("reaching units qa, agents scout, external parties vendor"),
        "{said}"
    );
}

/// An external party taken off a key that reaches the whole subtree is said.
#[test]
fn what_a_key_no_longer_gets_is_said() {
    let mut with = definition();
    let terms = "/root/agentDelegations/0";
    set(&mut with, terms, "wholeSubtree", &json!(true));
    let mut without = with.clone();
    set(&mut with, terms, "externals", &json!(["vendor"]));
    set(&mut with, terms, "perHour", &json!(3));
    set(&mut without, terms, "externals", &json!([]));
    assert_eq!(
        describe(Some(&read(&with)), &read(&without)),
        "acme: change the key of unit dev for agent scout: no external parties, no limit on versions an hour"
    );
}

/// A term that differs is said even where both its values read alike.
#[test]
fn a_term_that_reads_alike_is_still_said() {
    let terms = "/root/agentDelegations/0";
    let mut before = definition();
    set(
        &mut before,
        terms,
        "until",
        &json!("2027-01-01T00:00:00Z\u{1}"),
    );
    let mut after = before.clone();
    set(
        &mut after,
        terms,
        "until",
        &json!("2027-01-01T00:00:00Z\u{2}"),
    );
    set(&mut after, terms, "weeklyBudgetCeilingUsd", &json!(10));
    let said = describe(Some(&read(&before)), &read(&after));
    assert!(
        said.contains("weekly budgets up to 10 USD, until 2027-01-01T00:00:00Z"),
        "{said}"
    );
}

#[test]
fn every_field_of_a_persons_key_is_said() {
    let mut base = definition();
    let held =
        json!([{ "unit": "qa", "account": "bob", "publicKey": key(7), "units": 3, "agents": 3 }]);
    set(&mut base, "/root", "delegations", &held);
    check_on::<Delegation>(&base, "/root/delegations/0", &["unit"], &[], |field| {
        Some(match field {
            "account" => [json!("bob"), json!("carol")],
            "publicKey" => [key(7), key(8)],
            "units" => [json!(3), json!(4)],
            "agents" => [json!(3), json!(4)],
            _ => return None,
        })
    });
}

/// An org with a second member, who has a phone.
fn with_bob() -> Value {
    let mut base = definition();
    let phone = json!({ "id": "phone", "label": "Phone", "publicKey": key(3), "addedAt": "2026-11-24T12:00:00Z" });
    let bob = json!({ "id": "bob", "label": "Bob", "account": "bob", "publicKey": key(2), "role": "member",
        "devices": [phone] });
    base["people"].as_array_mut().unwrap().push(bob);
    base
}

/// Each device of a member who is added is named, ahead of the member.
#[test]
fn the_devices_of_a_new_member_are_named() {
    let mut after = with_bob();
    let tab = json!({ "id": "tab", "label": "Tab", "publicKey": key(4), "addedAt": "2026-11-24T12:00:00Z" });
    after["people"][1]["devices"]
        .as_array_mut()
        .unwrap()
        .push(tab);
    assert_eq!(
        describe(Some(&read(&definition())), &read(&after)),
        "acme: add device \"Phone\" for bob, state no place where the key of device phone of bob is kept, add device \"Tab\" for bob, state no place where the key of device tab of bob is kept, add member bob (\"Bob\")"
    );
}

#[test]
fn every_field_of_a_member_is_said() {
    check_on::<Person>(&with_bob(), "/people/1", &["id"], &[], |field| {
        Some(match field {
            "label" => [json!("Bob"), json!("Robert")],
            "account" => [json!("bob"), json!("carol")],
            "publicKey" => [key(2), key(5)],
            "role" => [json!("member"), json!("answerer")],
            "devices" => [
                json!([]),
                json!([{ "id": "tab", "label": "Tab", "publicKey": key(4),
                "addedAt": "2026-11-24T12:00:00Z" }]),
            ],
            "formerly" => [Value::Null, json!(["designer"])],
            "askAbout" => [Value::Null, json!(["billing"])],
            "hostedBy" => [Value::Null, json!("root")],
            "department" => [Value::Null, json!("dev")],
            "unit" => [Value::Null, json!("dev")],
            "kind" => [Value::Null, json!("node")],
            _ => return None,
        })
    });
}

#[test]
fn every_field_of_a_device_is_said() {
    let at = "/people/1/devices/0";
    check_on::<Device>(&with_bob(), at, &["id"], &[], |field| {
        Some(match field {
            "label" => [json!("Phone"), json!("Old phone")],
            "publicKey" => [key(3), key(4)],
            "addedAt" => [json!("2026-11-24T12:00:00Z"), json!("2026-12-01T00:00:00Z")],
            "custody" => [json!("hardware"), json!("browser")],
            _ => return None,
        })
    });
}

#[test]
fn every_field_of_a_seat_an_external_party_an_agent_and_a_kpi_is_said() {
    let mut base = with_bob();
    set(
        &mut base,
        "",
        "seats",
        &json!([{ "id": "designer", "label": "Designer" }]),
    );
    let vendor = json!([{ "id": "vendor", "label": "Vendor", "relays": ["alice"] }]);
    set(&mut base, "", "externals", &vendor);
    let speed = json!([{ "id": "speed", "label": "Speed", "kind": "product", "unit": "count", "goodWhen": "higher" }]);
    set(&mut base, "", "kpis", &speed);
    check_on::<Seat>(&base, "/seats/0", &["id"], &[], |field| {
        Some(match field {
            "label" => [json!("Designer"), json!("Artist")],
            "department" | "unit" => [Value::Null, json!("dev")],
            "askAbout" => [Value::Null, json!(["logos"])],
            "relays" => [Value::Null, json!(["bob"])],
            _ => return None,
        })
    });
    check_on::<External>(&base, "/externals/0", &["id"], &[], |field| {
        Some(match field {
            "label" => [json!("Vendor"), json!("Supplier")],
            "askAbout" => [Value::Null, json!(["parts"])],
            "relays" => [json!(["alice"]), json!(["bob"])],
            "addedBy" => [Value::Null, json!("scout")],
            _ => return None,
        })
    });
    check_on::<Agent>(&base, "/agents/0", &["id"], &[], |field| {
        Some(match field {
            "label" => [json!("Scout"), json!("Guide")],
            "unit" => [json!("dev"), json!("qa")],
            "job" | "brief" => [Value::Null, json!("Look")],
            "runsOn" => [Value::Null, json!({ "product": "codex" })],
            "addedBy" => [Value::Null, json!("scout")],
            _ => return None,
        })
    });
}

/// Two keys of one unit are told apart by their agent, when one of them comes and when it goes.
#[test]
fn the_key_of_one_agent_is_not_the_key_of_another() {
    let of_scout = definition();
    let mut second = delegation();
    set(&mut second, "", "agent", &json!("guide"));
    let mut both = of_scout.clone();
    let keys = json!([delegation(), second]);
    set(&mut both, "/root", "agentDelegations", &keys);
    let come = every_change(&read(&of_scout), &read(&both));
    assert!(
        come.len() == 1 && come[0].starts_with("set a key of unit dev for agent guide ("),
        "{come:?}"
    );
    assert_eq!(
        every_change(&read(&both), &read(&of_scout)),
        ["remove the key of unit dev for agent guide"]
    );
}

/// A team that only the hardware may write to is said to be that, not to be open to browsers.
#[test]
fn who_may_write_to_a_team_is_said_as_it_is_written() {
    let before = definition();
    let mut after = before.clone();
    let talk = json!({ "custody": ["hardware"] });
    set(&mut after, "/units/0/team", "talk", &talk);
    assert_eq!(
        every_change(&read(&before), &read(&after)),
        ["let only the hardware write to the agents of team dev"]
    );
}

/// Retiring the id of a removed agent goes with the removal, which is said once, whoever else stays.
#[test]
fn retiring_the_id_of_a_removed_agent_is_not_said_beside_the_removal() {
    let mut before = definition();
    let agents = json!([
        { "id": "scout", "label": "Scout", "unit": "dev" },
        { "id": "guide", "label": "Guide", "unit": "dev" },
    ]);
    set(&mut before, "", "agents", &agents);
    let mut after = definition();
    set(&mut after, "", "retiredAgents", &json!(["guide"]));
    let said = every_change(&read(&before), &read(&after));
    assert!(
        said.len() == 1 && said[0].starts_with("remove agent guide"),
        "{said:?}"
    );
}
