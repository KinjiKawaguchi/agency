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
    held.noticed_over(&read(before)).unwrap()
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

/// Sentences that another release held it with have no fields: they stay as they are, in their order, and are bounded the
/// same way.
#[test]
fn older_sentences_stay_in_the_notice_as_far_as_a_push_holds_them() {
    let [before, after] = versions(|after| after["units"][0]["plan"] = plan(8880));
    let older = vec![
        "change team dev".to_owned(),
        "change seat designer".to_owned(),
    ];
    assert_eq!(
        told(&before, &held(&after, older)),
        format!("{OPENING}change team dev; change seat designer")
    );
    let many: Vec<String> = (0..100).map(|n| format!("change seat seat-{n}")).collect();
    let said = told(&before, &held(&after, many.clone()));
    assert!(said.len() < 800, "{} octets: {said}", said.len());
    let named = said.matches("change seat").count();
    assert!(named > 3);
    assert_eq!(
        said,
        format!(
            "{OPENING}{}; and {} more",
            many[..named].join("; "),
            100 - named
        )
    );
}

#[test]
fn a_hidden_character_in_a_held_sentence_is_shown_as_a_mark() {
    let [before, after] = versions(|_| {});
    let hiding = vec!["change \u{202e}team dev".to_owned()];
    assert_eq!(
        told(&before, &held(&after, hiding)),
        format!("{OPENING}change ?team dev")
    );
}
