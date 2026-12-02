mod support;
use desktop_client::Error;
use desktop_inbox::{AccountKey, Group, Inbox, ReadStatus};
use serde_json::json;
use support::*;

#[test]
fn loading_and_failure_never_invent_empty_counts() {
    let inbox = Inbox::new(account());
    assert_eq!(inbox.status(), ReadStatus::NotStarted);
    assert!(inbox.visible().is_none());
    assert_eq!(inbox.group_count(Group::Question), None);
    let (loading, token) = inbox.begin_refresh();
    assert_eq!(loading.status(), ReadStatus::Loading);
    assert!(loading.data().is_none());
    let failed = loading.finish_refresh(&token, Err(Error::Transport), root_title);
    assert_eq!(failed.status(), ReadStatus::Failed(Error::Transport));
    assert!(failed.visible().is_none());
    assert_eq!(failed.group_count(Group::Question), None);
    let empty = complete(&failed, snapshot(vec![]));
    assert_eq!(empty.status(), ReadStatus::Ready);
    assert_eq!(empty.visible().unwrap().len(), 0);
    assert_eq!(empty.group_count(Group::Question), Some(0));
    assert_eq!(empty.data().unwrap().waiting_people(), 0);
}

#[test]
fn failed_refresh_keeps_the_last_answer_and_selection() {
    let initial = loaded(vec![team("acme", "app", "Kept title", vec![])]);
    let key = initial.visible().unwrap()[0].key.clone();
    let selected = initial.open(&key);
    let (loading, token) = selected.begin_refresh();
    assert_eq!(loading.visible().unwrap()[0].title(), "Kept title");
    for error in [
        Error::Transport,
        Error::InvalidResponse,
        Error::UpdateApp,
        Error::NotAdmitted,
    ] {
        let failed = loading.finish_refresh(&token, Err(error), root_title);
        assert_eq!(failed.status(), ReadStatus::Failed(error));
        assert!(
            failed.data().is_some(),
            "a failed refresh retains its last complete answer"
        );
        assert_eq!(failed.visible().unwrap()[0].title(), "Kept title");
        assert_eq!(failed.data().unwrap().waiting_people(), 1);
        assert_eq!(&failed.selected().unwrap().key, &key);
    }
}

#[test]
fn only_the_current_refresh_may_complete_once() {
    let (first, old) = Inbox::new(account()).begin_refresh();
    let (second, current) = first.begin_refresh();
    let ignored = second.finish_refresh(
        &old,
        Ok(snapshot(vec![team("acme", "app", "Old", vec![])])),
        root_title,
    );
    assert_eq!(ignored.status(), ReadStatus::Loading);
    assert!(ignored.data().is_none());
    let ready = ignored.finish_refresh(
        &current,
        Ok(snapshot(vec![team("acme", "app", "Current", vec![])])),
        root_title,
    );
    let late = ready.finish_refresh(&old, Err(Error::Transport), root_title);
    let duplicate = late.finish_refresh(&current, Ok(snapshot(vec![])), root_title);
    assert_eq!(duplicate.status(), ReadStatus::Ready);
    assert_eq!(duplicate.group_count(Group::Question), Some(1));
    assert_eq!(duplicate.visible().unwrap()[0].title(), "Current");
}

#[test]
fn switching_away_and_back_clears_state_and_rejects_old_completions() {
    let initial = loaded(vec![team(
        "acme",
        "app",
        "Private title",
        vec![post("Reply", None)],
    )]);
    let key = initial.visible().unwrap()[0].key.clone();
    let (busy, old) = initial
        .open(&key)
        .toggle_group(Group::Question)
        .with_filters(initial.filters().with_query("Private"))
        .begin_refresh();
    let other = AccountKey::new("https://other.example.com", "alice").unwrap();
    let switched = busy.switch_account(other);
    assert_eq!(switched.status(), ReadStatus::NotStarted);
    assert!(switched.visible().is_none());
    assert!(switched.selected().is_none());
    assert_eq!(switched.filters().count(), 0);
    assert!(switched.expanded(Group::Question));
    let (returned, fresh) = switched.switch_account(account()).begin_refresh();
    let ignored = returned.finish_refresh(&old, Ok(snapshot(vec![])), root_title);
    assert_eq!(ignored.status(), ReadStatus::Loading);
    assert!(ignored.data().is_none());
    let ready = ignored.finish_refresh(
        &fresh,
        Ok(snapshot(vec![team(
            "acme",
            "app",
            "Private title",
            vec![post("Reply", None)],
        )])),
        root_title,
    );
    assert!(ready.has_new_reply(&key));
    assert!(ready.selected().is_none());
}

#[test]
fn another_accounts_answer_is_a_failure_not_a_replacement() {
    let initial = loaded(vec![team("acme", "app", "Alice", vec![])]);
    let teams = vec![team("acme", "app", "Bob", vec![])];
    let me = overlay(
        &me_for(&teams),
        json!({"account":{"id":"bob", "label":"BOB"}}),
    );
    let (loading, token) = initial.begin_refresh();
    let result = loading.finish_refresh(&token, read(me, teams), root_title);
    assert_eq!(result.status(), ReadStatus::Failed(Error::InvalidResponse));
    assert_eq!(result.visible().unwrap()[0].title(), "Alice");
}

#[test]
fn partial_client_reads_are_not_published_as_complete() {
    let initial = loaded(vec![team("acme", "app", "Kept", vec![])]);
    let teams = vec![
        team("acme", "app", "First", vec![]),
        team("acme", "other", "Missing", vec![]),
    ];
    let (loading, token) = initial.begin_refresh();
    let partial = read(me_for(&teams), vec![teams[0].clone()]);
    assert!(matches!(partial, Err(Error::Transport)));
    let failed = loading.finish_refresh(&token, partial, root_title);
    assert_eq!(failed.status(), ReadStatus::Failed(Error::Transport));
    assert_eq!(failed.visible().unwrap().len(), 1);
    assert_eq!(failed.visible().unwrap()[0].title(), "Kept");
}
