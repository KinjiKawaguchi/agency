mod support;
use desktop_inbox::Scope;
use support::*;

#[test]
fn opening_acknowledges_only_the_scoped_request() {
    let inbox = loaded(vec![
        team("acme", "app", "One", vec![post("Reply", None)]),
        team("acme", "other", "Two", vec![post("Reply", None)]),
        team("other", "app", "Three", vec![post("Reply", None)]),
    ]);
    let keys: Vec<_> = inbox
        .visible()
        .unwrap()
        .iter()
        .map(|row| row.key.clone())
        .collect();
    assert!(keys.iter().all(|key| inbox.has_new_reply(key)));
    let opened = inbox.open(&keys[0]);
    assert!(!opened.has_new_reply(&keys[0]));
    assert!(opened.has_new_reply(&keys[1]));
    assert!(opened.has_new_reply(&keys[2]));
    assert_eq!(&opened.selected().unwrap().key, &keys[0]);
}

#[test]
fn later_or_replaced_replies_need_a_new_acknowledgement() {
    let first = loaded(vec![team(
        "acme",
        "app",
        "Title",
        vec![post("First", None)],
    )]);
    let key = first.visible().unwrap()[0].key.clone();
    let opened = first.open(&key);
    let replaced = complete(
        &opened,
        snapshot(vec![team(
            "acme",
            "app",
            "Title",
            vec![post("Replaced", None)],
        )]),
    );
    assert!(replaced.has_new_reply(&key));
    assert!(replaced.selected().is_some());
    let read = replaced.open(&key);
    assert!(!read.has_new_reply(&key));
    let later = complete(
        &read,
        snapshot(vec![team(
            "acme",
            "app",
            "Title",
            vec![post("Replaced", None), post("Later", None)],
        )]),
    );
    assert!(later.has_new_reply(&key));
    assert_eq!(later.visible().unwrap()[0].post_count(), Some(3));
}

#[test]
fn own_posts_use_by_not_the_viewers_runtime_name() {
    let own = overlay(
        &post("Mine", Some("alice")),
        serde_json::json!({"from":"different-name"}),
    );
    let initial = loaded(vec![team("acme", "app", "Title", vec![own.clone()])]);
    let key = initial.visible().unwrap()[0].key.clone();
    assert!(!initial.has_new_reply(&key));
    assert_eq!(initial.visible().unwrap()[0].post_count(), Some(2));
    let others = complete(
        &initial,
        snapshot(vec![team(
            "acme",
            "app",
            "Title",
            vec![own, post("Other member", Some("bob"))],
        )]),
    );
    assert!(others.has_new_reply(&key));
    let read = others.open(&key);
    let own_edit = overlay(
        &post("Edited own words", Some("alice")),
        serde_json::json!({"from":"different-name"}),
    );
    let updated = complete(
        &read,
        snapshot(vec![team(
            "acme",
            "app",
            "Title",
            vec![own_edit, post("Other member", Some("bob"))],
        )]),
    );
    assert!(!updated.has_new_reply(&key));
}

#[test]
fn disappearing_requests_keep_acknowledgement_but_not_selection() {
    let source = team("acme", "app", "Title", vec![post("Reply", None)]);
    let first = loaded(vec![source.clone()]);
    let key = first.visible().unwrap()[0].key.clone();
    let gone = complete(&first.open(&key), snapshot(vec![]));
    assert!(gone.selected().is_none());
    let returned = complete(&gone, snapshot(vec![source]));
    assert!(!returned.has_new_reply(&key));
    assert!(returned.selected().is_none());
    let changed = complete(
        &returned,
        snapshot(vec![team(
            "acme",
            "app",
            "Title",
            vec![post("New reply", None)],
        )]),
    );
    assert!(changed.has_new_reply(&key));
}

#[test]
fn filters_clear_hidden_selection_and_reject_hidden_open_events() {
    let initial = loaded(vec![
        team("acme", "app", "One", vec![post("Reply", None)]),
        team("acme", "other", "Two", vec![]),
    ]);
    let keys: Vec<_> = initial
        .visible()
        .unwrap()
        .iter()
        .map(|row| row.key.clone())
        .collect();
    let opened = initial.open(&keys[0]);
    let filtered = opened.with_filters(
        opened
            .filters()
            .toggle_scope(Scope::Team(keys[1].team().unwrap().clone())),
    );
    assert!(filtered.selected().is_none());
    assert!(filtered.open(&keys[0]).selected().is_none());
    assert!(filtered.open(&keys[0]).clear_filters().selected().is_none());
    let cleared = filtered.clear_filters();
    assert!(cleared.selected().is_none());
    assert!(cleared.open(&keys[1]).close().selected().is_none());
}

#[test]
fn reply_counts_ignore_removal_and_count_identical_new_occurrences() {
    let initial = loaded(vec![team(
        "acme",
        "app",
        "Title",
        vec![post("Old", None), post("Kept", None)],
    )]);
    let key = initial.visible().unwrap()[0].key.clone();
    assert_eq!(initial.new_reply_count(&key), Some(2));
    let read = initial.open(&key);
    let reordered = complete(
        &read,
        snapshot(vec![team(
            "acme",
            "app",
            "Title",
            vec![post("Kept", None), post("Old", None)],
        )]),
    );
    assert_eq!(reordered.new_reply_count(&key), Some(0));
    let removed = complete(
        &reordered,
        snapshot(vec![team("acme", "app", "Title", vec![post("Kept", None)])]),
    );
    assert_eq!(removed.new_reply_count(&key), Some(0));
    assert!(!removed.has_new_reply(&key));
    let identical = complete(
        &removed,
        snapshot(vec![team(
            "acme",
            "app",
            "Title",
            vec![post("Kept", None), post("Kept", None)],
        )]),
    );
    assert_eq!(identical.new_reply_count(&key), Some(1));
    assert!(identical.has_new_reply(&key));
    let opened = identical.open(&key);
    assert_eq!(opened.new_reply_count(&key), Some(0));
    let unavailable = opened.switch_account(account());
    assert_eq!(unavailable.new_reply_count(&key), None);
}
