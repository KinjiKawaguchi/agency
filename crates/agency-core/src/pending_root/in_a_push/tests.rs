use super::*;
use crate::change_words::every_change_leading_first;
use agency_proto::{AccountKey, Id, Signed};
use serde_json::{json, Value};

const OPENING: &str = "sign what the agent scout changed in unit dev: ";

fn read(definition: &Value) -> OrgDefinition {
    serde_json::from_value(definition.clone()).unwrap()
}

/// A team with a plan, and a seat alice answers for.
fn org() -> Value {
    let key = |seed: u8| json!(AccountKey::from_seed([seed; 32]).public());
    json!({
        "org": "acme", "label": "Acme", "version": 1, "prev": null, "at": "2026-11-24T12:00:00Z",
        "root": { "account": "alice", "publicKey": key(1) },
        "people": [{ "id": "alice", "label": "Alice", "account": "alice", "publicKey": key(1), "role": "member" }],
        "shape": 2,
        "units": [
            { "id": "dev", "label": "Dev", "team": { "node": "https://host.example" }, "plan": plan(7770) },
            { "id": "ops", "label": "Ops" },
        ],
        "agents": [{ "id": "scout", "label": "Scout", "unit": "dev" }],
        "seats": [{ "id": "designer", "label": "Designer" }],
    })
}

fn plan(usd: u32) -> Value {
    json!({ "weeklyBudgetUsd": usd,
        "allocation": { "newFeature": 100, "improvement": 0, "maintenance": 0, "debt": 0, "incident": 0 } })
}

/// The version `after` of scout's key, held with `sentences`.
fn held(after: &Value, sentences: Vec<String>) -> PendingRootChange {
    let id = |raw: &str| Id::parse(raw).unwrap();
    let key = AccountKey::from_seed([6; 32]);
    let doc = Signed::sign_agent_unit(read(after), id("dev"), id("scout"), None, &key).unwrap();
    PendingRootChange {
        id: "h".repeat(43),
        org: id("acme"),
        received_at: "2026-12-21T00:00:00Z".into(),
        order: 1,
        change: RootChange::Unit {
            held: Box::new(doc),
            changes: sentences,
        },
        signed_version: None,
        signing: None,
        approvals: vec![],
    }
}

fn sentences(before: &Value, after: &Value) -> Vec<String> {
    every_change_leading_first(&read(before), &read(after))
        .into_iter()
        .map(|(words, _)| words)
        .collect()
}

/// `org()` and its next version with `edit` made.
fn versions(edit: impl FnOnce(&mut Value)) -> [Value; 2] {
    let before = org();
    let mut after = before.clone();
    after["version"] = json!(2);
    edit(&mut after);
    [before, after]
}

fn told(before: &Value, held: &PendingRootChange) -> String {
    let RootChange::Unit { held, .. } = &held.change else {
        panic!("no version of an agent: {held:?}");
    };
    told_over(&read(before), held)
}

#[test]
fn the_notice_of_a_held_version_withholds_what_the_notice_of_an_agents_version_does() {
    let [before, after] = versions(|after| {
        after["units"][0]["plan"] = plan(8880);
        after["seats"][0]["relays"] = json!(["alice"]);
        after["units"][1]["label"] = json!("Operations");
    });
    let held = held(&after, sentences(&before, &after));
    assert_eq!(
        told(&before, &held),
        format!("{OPENING}change who answers for seat designer; change the plan of team dev; rename department ops from \"Ops\" to \"Operations\"")
    );
    let shown = held.what();
    assert!(
        shown.contains("let alice answer") && shown.contains("8880"),
        "the owner reads all of it before signing: {shown}"
    );
}

#[test]
fn the_notice_of_a_long_held_version_names_what_weighs_most_and_counts_the_rest() {
    let [before, after] = versions(|after| {
        after["seats"] = (0..60)
            .map(|n| json!({ "id": format!("seat-{n}"), "label": format!("Seat {n}"), "unit": "ops" }))
            .collect();
        after["units"][1]["weeklyBudgetUsd"] = json!(60);
        after["agents"] = json!([{ "id": "scout", "label": "Scout", "unit": "ops" }]);
        for n in 0..60 {
            let unit = json!({ "id": format!("u-{n}"), "label": "U", "team": { "node": "https://host.example" } });
            after["units"].as_array_mut().unwrap().push(unit);
        }
    });
    let held = held(&after, sentences(&before, &after));
    assert!(held.what().len() > 4_096);
    let said = told(&before, &held);
    assert!(said.len() < 800, "{} octets: {said}", said.len());
    let first = format!("{OPENING}place team u-0 on the node https://host.example; ");
    assert!(said.starts_with(&first), "{said}");
    assert!(said.ends_with(" more"), "{said}");
}

/// The sentences another release held it with may say what a push withholds, in words this release does not know. The
/// notice has today's words, and the owner still reads the kept ones, which the change is known by.
#[test]
fn a_version_held_in_other_words_is_told_in_todays_and_withholds_the_same() {
    let [before, after] = versions(|after| {
        after["units"][0]["plan"] = plan(8880);
        after["seats"][0]["relays"] = json!(["alice"]);
    });
    let other = vec![
        "from now on alice answers for the seat designer".to_owned(),
        "raise the plan of team dev from 7770 to 8880 USD".to_owned(),
    ];
    let held_as = |kept: Vec<String>| held(&after, kept);
    let said = told(&before, &held_as(other.clone()));
    assert_eq!(
        said,
        format!("{OPENING}change who answers for seat designer; change the plan of team dev")
    );
    assert_eq!(said, told(&before, &held_as(sentences(&before, &after))));
    let kept = held_as(other.clone());
    assert_eq!(kept.what(), format!("{OPENING}{}", other.join("; ")));
    assert_eq!(kept.as_ref_for_desk().changes, other);
}

#[test]
fn a_hidden_character_in_a_name_is_shown_as_a_mark() {
    let [before, after] = versions(|after| after["units"][1]["label"] = json!("Op\u{202e}s"));
    let said = told(&before, &held(&after, vec![]));
    assert_eq!(
        said,
        format!("{OPENING}rename department ops from \"Ops\" to \"Op?s\"")
    );
}
