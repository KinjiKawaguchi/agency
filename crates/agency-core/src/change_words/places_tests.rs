//! Where a change put something, and what it became: from the two versions alone, and only where one value says it all.
use super::complete_tests::{definition, key, read, set};
use super::every_change_with_fields;
use agency_proto::history::{ChangeOutcome, ChangeStep, HistoryChange, NamedId, RootStep};
use agency_proto::org::Role;
use agency_proto::Id;
use serde_json::{json, Value};

/// `definition` with a department `product` ("Product") and a member bob in no unit.
fn base() -> Value {
    let mut base = definition();
    let units = base["units"].as_array_mut().unwrap();
    units.push(json!({ "id": "product", "label": "Product" }));
    let people = base["people"].as_array_mut().unwrap();
    people.push(json!({ "id": "bob", "label": "Bob", "account": "bob", "publicKey": key(3), "role": "member" }));
    base
}

/// The fields of the sentence `words` of the change from `before` to `after`.
fn fields_of(before: &Value, after: &Value, words: &str) -> HistoryChange {
    let all = every_change_with_fields(&read(before), &read(after));
    let found = all.iter().find(|(said, _)| said == words);
    found
        .unwrap_or_else(|| panic!("no {words:?} in {all:?}"))
        .1
        .clone()
}

/// The place and the outcome of the sentence `words` when `edits` (an object, its field and the value) are made.
fn after_edits(
    before: &Value,
    edits: &[(&str, &str, Value)],
    words: &str,
) -> (Option<String>, Option<ChangeOutcome>) {
    let mut after = before.clone();
    for (at, field, value) in edits {
        set(&mut after, at, field, value);
    }
    let fields = fields_of(before, &after, words);
    (fields.place, fields.became)
}

fn unit(name: &str) -> Option<ChangeOutcome> {
    Some(ChangeOutcome::unit(name))
}

#[test]
fn what_is_added_names_the_unit_it_is_in_and_nothing_where_it_is_in_none() {
    let before = base();
    let mut after = before.clone();
    after["units"].as_array_mut().unwrap().extend([
        json!({ "id": "screens", "label": "Screens", "parent": "product" }),
        json!({ "id": "web", "label": "Web", "parent": "screens", "team": { "node": "https://host.example" } }),
        json!({ "id": "top", "label": "Top" }),
    ]);
    after["agents"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "id": "builder", "label": "Builder", "unit": "web" }));
    after["people"].as_array_mut().unwrap().push(json!({
        "id": "carol", "label": "Carol", "account": "carol", "publicKey": key(4), "role": "answerer", "unit": "web"
    }));
    after["seats"] = json!([{ "id": "designer", "label": "Designer", "unit": "screens" }]);
    let place = |words: &str| fields_of(&before, &after, words).place;
    assert_eq!(
        place("add department screens (\"Screens\") to unit product").as_deref(),
        Some("Product")
    );
    assert_eq!(
        place("add team web (\"Web\") to unit screens").as_deref(),
        Some("Screens")
    );
    assert_eq!(
        place("add agent builder (\"Builder\") to unit web").as_deref(),
        Some("Web")
    );
    assert_eq!(
        place("add seat designer (\"Designer\") to unit screens").as_deref(),
        Some("Screens")
    );
    assert_eq!(place("add department top (\"Top\")"), None);
    let carol = fields_of(
        &before,
        &after,
        "add member carol (\"Carol\") to unit web as answerer",
    );
    assert_eq!(carol.place.as_deref(), Some("Web"));
    assert_eq!(carol.became, Some(ChangeOutcome::Role(Role::Answerer)));
    // Its node is no move: the team was nowhere before.
    let placed = fields_of(
        &before,
        &after,
        "place team web on the node https://host.example",
    );
    assert_eq!(placed.became, Some(ChangeOutcome::Step(ChangeStep::Placed)));
    assert_eq!(placed.place.as_deref(), Some("Host"));
}

#[test]
fn what_only_moved_names_the_unit_it_is_in_now() {
    let mut before = base();
    before["seats"] = json!([{ "id": "designer", "label": "Designer", "unit": "dev" }]);
    let to = |at: &str, field: &str, words: &str| {
        after_edits(&before, &[(at, field, json!("product"))], words)
    };
    assert_eq!(
        to(
            "/units/1",
            "parent",
            "move department qa from unit dev to unit product"
        ),
        (None, unit("Product"))
    );
    assert_eq!(
        to("/units/0", "parent", "move team dev to unit product"),
        (None, unit("Product"))
    );
    assert_eq!(
        to(
            "/agents/0",
            "unit",
            "move agent scout from unit dev to unit product"
        ),
        (None, unit("Product"))
    );
    assert_eq!(
        to("/people/1", "unit", "move member bob to unit product"),
        (None, unit("Product"))
    );
    assert_eq!(
        to(
            "/seats/0",
            "unit",
            "move seat designer from unit dev to unit product"
        ),
        (None, unit("Product"))
    );
}

fn plan() -> Value {
    json!({
        "allocation": { "newFeature": 100, "improvement": 0, "maintenance": 0, "debt": 0, "incident": 0 },
        "weeklyBudgetUsd": 10
    })
}

/// Of two things that changed of one entry, each has its line, and the unit stands on the move alone.
fn check_move_with_edit(at: &str, field: &str, what: &str, more: &str, value: Value, said: &str) {
    let mut before = base();
    before["seats"] = json!([{ "id": "designer", "label": "Designer", "unit": "dev" }]);
    let mut after = before.clone();
    set(&mut after, at, field, &json!("product"));
    set(&mut after, at, more, &value);
    let is_in_dev = ["department qa", "agent scout", "seat designer"].contains(&what);
    let from = if is_in_dev { " from unit dev" } else { "" };
    let words = format!("move {what}{from} to unit product");
    let moved = fields_of(&before, &after, &words);
    assert_eq!(moved.became, unit("Product"), "{words}");
    assert_eq!(
        moved.unit.as_ref().map(Id::as_str),
        Some("product"),
        "{words}"
    );
    assert_eq!(fields_of(&before, &after, said).unit, None, "{said}");
    let all = every_change_with_fields(&read(&before), &read(&after));
    let general = format!("change {what}");
    assert!(all.iter().all(|(words, _)| *words != general), "{all:?}");
}

#[test]
fn a_move_and_another_edit_together_have_a_line_each() {
    for (at, field, what, more, value, said) in [
        (
            "/units/1",
            "parent",
            "department qa",
            "head",
            json!("scout"),
            "make scout the head of department qa",
        ),
        (
            "/units/0",
            "parent",
            "team dev",
            "plan",
            plan(),
            "plan a weekly budget of 10 USD for team dev",
        ),
        (
            "/agents/0",
            "unit",
            "agent scout",
            "brief",
            json!("Look"),
            "set the brief of agent scout",
        ),
        (
            "/people/1",
            "unit",
            "member bob",
            "askAbout",
            json!(["billing"]),
            "say what to ask member bob about",
        ),
        (
            "/seats/0",
            "unit",
            "seat designer",
            "relays",
            json!(["bob"]),
            "let bob answer for seat designer, in place of the team's owner",
        ),
    ] {
        check_move_with_edit(at, field, what, more, value, said);
    }
}

#[test]
fn a_unit_moved_out_of_its_parent_has_no_destination() {
    let top = [("/units/1", "parent", Value::Null)];
    assert_eq!(
        after_edits(&base(), &top, "take department qa out of unit dev"),
        (None, Some(ChangeOutcome::Step(ChangeStep::NoUnit)))
    );
}

#[test]
fn a_team_that_changes_both_plan_and_node_names_the_node_in_its_own_line() {
    let before = base();
    let both = [
        ("/units/0/team", "node", json!("https://lab.example")),
        ("/units/0", "plan", plan()),
    ];
    let words = "plan a weekly budget of 10 USD for team dev";
    let budget = Some(ChangeOutcome::PlannedWeeklyBudgetUsd(10));
    assert_eq!(after_edits(&before, &both, words), (None, budget));
    let lab = Some(ChangeOutcome::node("https://lab.example"));
    let words = "move team dev to the node https://lab.example";
    assert_eq!(after_edits(&before, &both, words), (None, lab));
}

/// A right that a member got in the version that moved it is said in a line of its own, which the move does not stand for.
#[test]
fn a_member_that_moved_and_got_a_key_a_role_or_a_seat_has_a_line_for_each() {
    let mut before = base();
    before["seats"] = json!([{ "id": "designer", "label": "Designer" }]);
    let role = Some(ChangeOutcome::Role(Role::Answerer));
    for (field, value, words, became) in [
        (
            "publicKey",
            key(8),
            "replace the key of member bob",
            Some(ChangeOutcome::Step(ChangeStep::NewKey)),
        ),
        ("role", json!("answerer"), "make bob an answerer", role),
        (
            "formerly",
            json!(["designer"]),
            "bob takes seat designer (\"Designer\")",
            Some(ChangeOutcome::Takes(NamedId::new(
                Id::parse("designer").unwrap(),
                Some("Designer"),
            ))),
        ),
    ] {
        let both = [
            ("/people/1", "unit", json!("product")),
            ("/people/1", field, value),
        ];
        assert_eq!(
            after_edits(&before, &both, words),
            (None, became),
            "{words}"
        );
        let moved = after_edits(&before, &both, "move member bob to unit product");
        assert_eq!(moved, (None, unit("Product")), "{words}");
    }
}

const LAB: &str = "https://lab.example";

fn named(origin: &str, label: &str) -> Value {
    json!({ "origin": origin, "label": label })
}

/// A move and a new team must identify the same node.
fn check_destination(was: Vec<Value>, is: Vec<Value>, expected: &str) {
    let mut before = base();
    before["nodes"] = json!(was);
    let mut after = before.clone();
    after["nodes"] = json!(is);
    set(&mut after, "/units/0/team", "node", &json!(LAB));
    let units = after["units"].as_array_mut().unwrap();
    units.push(json!({ "id": "web", "label": "Web", "team": { "node": LAB } }));
    let moved = fields_of(
        &before,
        &after,
        "move team dev to the node https://lab.example",
    );
    assert_eq!(moved.became, Some(ChangeOutcome::node(expected)));
    let placed = fields_of(
        &before,
        &after,
        "place team web on the node https://lab.example",
    );
    assert_eq!(placed.place.as_deref(), Some(expected));
}

#[test]
fn a_node_is_named_by_its_origin_where_its_name_could_mean_another() {
    let host = || named("https://host.example", "Host");
    let lab = || named(LAB, "Lab");
    let other = |label: &str| named("https://other.example", label);
    check_destination(vec![host()], vec![host(), lab()], "Lab");
    check_destination(vec![host()], vec![host(), named(LAB, "Host")], LAB);
    check_destination(vec![host()], vec![host(), named(LAB, " hOST")], LAB);
    check_destination(vec![host(), other("Lab")], vec![host(), lab()], LAB);
    check_destination(
        vec![host(), other("Lab")],
        vec![host(), other("Old"), lab()],
        LAB,
    );
    check_destination(vec![host(), lab()], vec![host(), lab()], "Lab");
}

#[test]
fn a_label_that_looks_like_an_origin_or_another_nodes_address_is_ambiguous() {
    let host = || named("https://host.example", "Host");
    for label in [
        "https://host.example",
        "https://none.example",
        "host.example",
    ] {
        check_destination(vec![host()], vec![host(), named(LAB, label)], LAB);
    }
    check_destination(
        vec![host(), named("https://other.example:8443", "Other")],
        vec![host(), named(LAB, "other.example")],
        LAB,
    );
    check_destination(vec![], vec![named(LAB, "host.example")], LAB);
    check_destination(
        vec![host()],
        vec![host(), named(LAB, "lab.example")],
        "lab.example",
    );
}

#[test]
fn a_team_that_goes_to_a_node_names_it_as_the_new_version_does_or_by_its_origin() {
    let before = base();
    let mut after = before.clone();
    set(
        &mut after,
        "/units/0/team",
        "node",
        &json!("https://lab.example"),
    );
    let words = "move team dev to the node https://lab.example";
    let origin = Some(ChangeOutcome::node("https://lab.example"));
    assert_eq!(fields_of(&before, &after, words).became, origin);
    after["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "origin": "https://lab.example", "label": "Lab" }));
    let lab = Some(ChangeOutcome::node("Lab"));
    assert_eq!(fields_of(&before, &after, words).became, lab);
    // A move in the org is a line of its own beside it.
    set(&mut after, "/units/0", "parent", &json!("product"));
    let moved = "move team dev to unit product";
    assert_eq!(fields_of(&before, &after, moved).became, unit("Product"));
    assert_eq!(fields_of(&before, &after, words).became, lab);
}

#[test]
fn a_name_is_the_one_of_the_version_that_made_the_change() {
    let before = base();
    let mut moved = before.clone();
    set(&mut moved, "/units/1", "parent", &json!("product"));
    let mut renamed = moved.clone();
    set(&mut renamed, "/units/2", "label", &json!("Products"));
    assert_eq!(
        fields_of(
            &before,
            &moved,
            "move department qa from unit dev to unit product"
        )
        .became,
        unit("Product")
    );
    // The version that renames the unit moves nothing.
    let later = every_change_with_fields(&read(&moved), &read(&renamed));
    assert!(
        later.iter().all(|(_, fields)| fields.unit.is_none()),
        "{later:?}"
    );
}

#[test]
fn a_recovery_that_starts_one_that_is_cancelled_and_a_new_root_key_are_three_things() {
    let before = {
        let mut before = base();
        set(&mut before, "/root", "recovery", &key(5));
        before
    };
    let mut started = before.clone();
    let pending = json!({ "publicKey": key(9) });
    set(&mut started, "/root", "pending", &pending);
    let mut moved = before.clone();
    set(&mut moved, "/root", "publicKey", &key(9));
    let step = |step| Some(ChangeOutcome::Root(step));
    assert_eq!(
        fields_of(&before, &started, "start a recovery").became,
        step(RootStep::RecoveryStarted)
    );
    assert_eq!(
        fields_of(&started, &before, "cancel the waiting recovery").became,
        step(RootStep::RecoveryCancelled)
    );
    assert_eq!(
        fields_of(&before, &moved, "move the root to a new key").became,
        step(RootStep::NewKey)
    );
}

#[test]
fn a_member_says_what_it_is_now() {
    let before = base();
    let mut after = before.clone();
    set(&mut after, "/people/1", "role", &json!("answerer"));
    let role = |role| Some(ChangeOutcome::Role(role));
    assert_eq!(
        fields_of(&before, &after, "make bob an answerer").became,
        role(Role::Answerer)
    );
    assert_eq!(
        fields_of(&after, &before, "make bob a member").became,
        role(Role::Member)
    );
}
