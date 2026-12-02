mod support;
use serde_json::{Value, json};
use support::*;

fn changed_field_is_unread(fields: Value) {
    let reply = overlay(&post("Same words", Some("bob")), json!({"choice":"yes"}));
    let initial = loaded(vec![team("acme", "app", "Title", vec![reply.clone()])]);
    let key = initial.visible().unwrap()[0].key.clone();
    let read = initial.open(&key);
    assert!(!read.has_new_reply(&key));
    let changed = complete(
        &read,
        snapshot(vec![team(
            "acme",
            "app",
            "Title",
            vec![overlay(&reply, fields)],
        )]),
    );
    assert_eq!(changed.new_reply_count(&key), Some(1));
    assert!(changed.has_new_reply(&key));
    assert!(!changed.open(&key).has_new_reply(&key));
}

#[test]
fn a_changed_reply_author_is_unread() {
    changed_field_is_unread(json!({"from":"other-author"}));
}

#[test]
fn a_changed_reply_time_is_unread() {
    changed_field_is_unread(json!({"at":"2026-01-03T00:00:00Z"}));
}

#[test]
fn a_changed_reply_account_is_unread() {
    changed_field_is_unread(json!({"by":"carol"}));
}

#[test]
fn a_changed_reply_choice_is_unread() {
    changed_field_is_unread(json!({"choice":"no"}));
}
