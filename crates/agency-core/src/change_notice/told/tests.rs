use super::super::{noticed, placed};
use crate::change_words::{every_change_leading_first, every_change_with_fields};
use agency_proto::history::{ChangeKind, ChangeOutcome, ChangeStep, ChangeSubject, HistoryChange};
use agency_proto::OrgDefinition;
use serde_json::{json, Value};

fn read(definition: &Value) -> OrgDefinition {
    serde_json::from_value(definition.clone()).unwrap()
}

/// The notice of the version that makes `after` of `before`, its words in the order of the history.
fn notice(before: &Value, after: &Value) -> String {
    let (words, fields): (Vec<String>, Vec<_>) =
        every_change_with_fields(&read(before), &read(after))
            .into_iter()
            .unzip();
    noticed("", &words, Some(&fields))
}

fn key(seed: u8) -> Value {
    json!(agency_proto::AccountKey::from_seed([seed; 32]).public())
}

/// A team with a plan that aims at a KPI and a target for it, and a seat and an external party bob answers for. Each
/// value a notice must not hold is a word of its own, and `value` is its version.
fn org(value: u32) -> Value {
    let word = |what: &str| format!("{what}{value}");
    let person = |id: &str, seed: u8| json!({ "id": id, "label": id, "account": id, "publicKey": key(seed), "role": "member" });
    json!({
        "org": "acme", "label": "Acme", "version": 1, "prev": null, "at": "2026-11-24T12:00:00Z",
        "root": { "account": "alice", "publicKey": key(1) },
        "people": [person("alice", 1), person("answerer1", 2), person("answerer2", 3)],
        "shape": 2,
        "units": [{ "id": "dev", "label": "Dev", "team": { "node": "https://host.example" },
            "plan": { "weeklyBudgetUsd": 7770 + value, "aims": [{ "epic": word("project"), "kpi": "speed" }],
                "allocation": { "newFeature": 50 + value, "improvement": 50 - value, "maintenance": 0, "debt": 0, "incident": 0 } },
            "targets": [{ "kpi": "speed", "value": format!("888{value}"), "by": "2026-12-31" }] }],
        "kpis": [{ "id": "speed", "label": word("KpiName"), "kind": "product", "unit": "count", "goodWhen": "higher",
            "shownToTeams": value == 2 }],
        "seats": [{ "id": "designer", "label": "Designer", "relays": [word("answerer")] }],
        "externals": [{ "id": "vendor", "label": "Vendor", "relays": [word("answerer")] }],
    })
}

#[test]
fn a_notice_says_that_a_plan_a_kpi_or_who_answers_changed_and_not_how() {
    let (one, two) = (org(1), org(2));
    let changed =
        "change who answers for seat designer; change who answers for external party vendor; \
        change the plan of team dev; change KPI speed; change the targets of unit dev";
    assert_eq!(notice(&one, &two), changed);
    let mut bare = two.clone();
    bare["units"][0].as_object_mut().unwrap().remove("plan");
    bare["units"][0].as_object_mut().unwrap().remove("targets");
    bare["seats"][0].as_object_mut().unwrap().remove("relays");
    let taken = "change who answers for seat designer; change the plan of team dev; change the targets of unit dev";
    assert_eq!(notice(&two, &bare), taken);
    assert_eq!(notice(&bare, &two), taken);
    for (from, to) in [(&one, &two), (&two, &one), (&two, &bare), (&bare, &two)] {
        let said = notice(from, to);
        for kept in ["KpiName", "project", "777", "888", "%", "answerer"] {
            assert!(!said.contains(kept), "{kept} is in the push: {said}");
        }
    }
}

/// Of what is added, the notice says that it is there: a KPI by its id alone and once, and that there is somebody who
/// answers.
#[test]
fn a_notice_says_what_is_added_and_neither_a_kpis_name_nor_who_answers() {
    let after = org(1);
    let mut before = after.clone();
    for list in ["kpis", "seats", "externals"] {
        before[list] = json!([]);
    }
    let unit = before["units"][0].as_object_mut().unwrap();
    unit.remove("plan");
    unit.remove("targets");
    let mut changes = after.clone();
    changes["units"] = before["units"].clone();
    assert_eq!(
        notice(&before, &changes),
        "say who answers for seat designer; say who answers for external party vendor; add KPI speed; \
        add seat designer (\"Designer\"); add external party vendor (\"Vendor\")"
    );
}

/// What a notice said of these before they had lines of their own is still what it says, as of any other change.
#[test]
fn another_change_is_said_in_the_words_of_the_history() {
    let (before, mut after) = (org(1), org(1));
    after["units"][0]["label"] = json!("Development");
    after["units"][0]["weeklyBudgetUsd"] = json!(40);
    let words: Vec<String> = every_change_leading_first(&read(&before), &read(&after))
        .into_iter()
        .map(|(words, _)| words)
        .collect();
    assert_eq!(notice(&before, &after), words.join("; "));
}

/// Changes of one KPI are said once, at the place of the one that weighs most, whichever comes first.
#[test]
fn what_is_said_once_stands_where_its_weightiest_change_does() {
    let of = |became: ChangeOutcome| {
        let mut fields =
            HistoryChange::new(ChangeKind::Changed, ChangeSubject::Kpi).with_id("speed");
        fields.became = Some(became);
        fields
    };
    let light = of(ChangeOutcome::name("Pace"));
    let heavy = of(ChangeOutcome::Step(ChangeStep::ShownToTeams));
    let words = ["one".to_owned(), "two".to_owned()];
    let alone = placed(&words[..1], std::slice::from_ref(&heavy));
    assert_eq!(alone[0].1, "change KPI speed");
    assert_ne!(alone, placed(&words[..1], std::slice::from_ref(&light)));
    for both in [[light.clone(), heavy.clone()], [heavy, light]] {
        assert_eq!(placed(&words, &both), alone);
    }
}

/// The moves of a reorganisation and who added each unit do not push out of a notice what a version changes few of.
#[test]
fn twenty_moves_leave_a_budget_a_node_a_key_and_a_removal_in_the_notice() {
    let seats = |unit: Option<&str>| -> Value {
        (0..20)
            .map(|n| json!({ "id": format!("seat-{n}"), "label": format!("Seat {n}"), "unit": unit }))
            .collect()
    };
    let mut before = org(1);
    before["units"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "id": "ops", "label": "Ops" }));
    before["agents"] = json!([{ "id": "scout", "label": "Scout", "unit": "dev" }, { "id": "bot", "label": "Bot" }]);
    let mut after = before.clone();
    before["seats"] = seats(None);
    after["seats"] = seats(Some("ops"));
    after["units"][1]["weeklyBudgetUsd"] = json!(60);
    after["units"][1]["addedBy"] = json!("scout");
    after["units"][0]["team"]["node"] = json!("https://new.example");
    after["nodes"] = json!([{ "origin": "https://new.example", "label": "New" }]);
    after["root"]["agentDelegations"] = json!([{ "unit": "dev", "agent": "scout", "publicKey": key(6), "units": [],
        "agents": [], "externals": [], "weeklyBudgetCeilingUsd": 0 }]);
    after["agents"] = json!([{ "id": "scout", "label": "Scout", "unit": "dev" }]);
    let said = notice(&before, &after);
    for one in [
        "add node https://new.example (\"New\")",
        "move team dev to the node https://new.example",
        "set a key of unit dev for agent scout",
        "set a weekly budget of 60 USD for unit ops",
        "remove agent bot",
    ] {
        assert!(said.contains(one), "{one} is not named: {said}");
    }
    assert!(said.contains("move seat seat-0 to unit ops"), "{said}");
    assert!(said.ends_with(" more"), "{said}");
}
