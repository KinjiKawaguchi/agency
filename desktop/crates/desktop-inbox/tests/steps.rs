mod support;
use desktop_inbox::{Group, Inbox, ItemKey, Step};
use serde_json::json;
use support::*;

/// Decisions `d-1`, `d-2` and questions `q-1`, `q-2`, listed by the node interleaved, all the viewer's, with the
/// changes held for the root key.
fn inbox() -> Inbox {
    let source = fixture("team-snapshot-local.json");
    let request = |id: &str, kind: &str| {
        overlay(
            &source["view"]["requests"][0],
            json!({"id": id, "title": id, "kind": kind}),
        )
    };
    let team = overlay(
        &source,
        json!({
            "mine": ["d-1", "q-1", "d-2", "q-2"],
            "view": overlay(&source["view"], json!({"requests": [
                request("d-1", "decision"), request("q-1", "question"),
                request("d-2", "decision"), request("q-2", "question"),
            ]})),
        }),
    );
    let me = overlay(
        &me_for(std::slice::from_ref(&team)),
        json!({"rootChanges": fixture("me-root-changes.json")["rootChanges"]}),
    );
    complete(&Inbox::new(account()), read(me, vec![team]).unwrap())
}

fn id(key: &ItemKey) -> &str {
    match key {
        ItemKey::Request { request, .. } => request,
        ItemKey::RootChange { change, .. } => change,
    }
}

fn ids(keys: &[ItemKey]) -> Vec<&str> {
    keys.iter().map(id).collect()
}

/// The request a step from `inbox` opens, by its id.
fn step(inbox: &Inbox, step: Step) -> Option<String> {
    inbox.step(step).map(|key| id(&key).to_owned())
}

fn opened(inbox: &Inbox, request: &str) -> Inbox {
    let key = inbox
        .step_order()
        .into_iter()
        .find(|key| id(key) == request)
        .unwrap();
    inbox.open(&key)
}

#[test]
fn the_order_is_the_lists_decisions_then_questions_without_held_changes() {
    let inbox = inbox();
    assert!(
        inbox
            .visible()
            .unwrap()
            .iter()
            .any(|row| row.group == Group::Signature),
        "the held changes are on the list"
    );
    assert_eq!(ids(&inbox.step_order()), ["d-1", "d-2", "q-1", "q-2"]);
}

#[test]
fn with_nothing_open_either_step_opens_the_first_request() {
    let inbox = inbox();
    assert_eq!(step(&inbox, Step::Next).as_deref(), Some("d-1"));
    assert_eq!(step(&inbox, Step::Previous).as_deref(), Some("d-1"));
    let change = inbox
        .visible()
        .unwrap()
        .into_iter()
        .find(|row| row.group == Group::Signature)
        .unwrap()
        .key
        .clone();
    assert_eq!(
        step(&inbox.open(&change), Step::Next).as_deref(),
        Some("d-1"),
        "a held change open is not a place in the order"
    );
}

#[test]
fn a_step_goes_to_the_next_or_the_one_before_and_stops_at_both_ends() {
    let inbox = inbox();
    assert_eq!(
        step(&opened(&inbox, "d-2"), Step::Next).as_deref(),
        Some("q-1")
    );
    assert_eq!(
        step(&opened(&inbox, "q-1"), Step::Previous).as_deref(),
        Some("d-2")
    );
    assert_eq!(step(&opened(&inbox, "q-2"), Step::Next), None);
    assert_eq!(step(&opened(&inbox, "d-1"), Step::Previous), None);
    assert_eq!(
        step(&Inbox::new(account()), Step::Next),
        None,
        "no list, no step"
    );
}

#[test]
fn a_folded_group_and_rows_the_conditions_hide_are_not_stepped_into() {
    let inbox = inbox();
    let folded = inbox.toggle_group(Group::Decision);
    assert_eq!(ids(&folded.step_order()), ["q-1", "q-2"]);
    assert_eq!(step(&folded, Step::Next).as_deref(), Some("q-1"));
    let narrowed = inbox.with_filters(inbox.filters().with_query("q-2"));
    assert_eq!(ids(&narrowed.step_order()), ["q-2"]);
}
