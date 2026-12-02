mod support;
use desktop_client::{Error, inbox::SourceKind};
use desktop_inbox::{AccountKey, Content, Group, Inbox, InboxData, ReadStatus, Scope};
use serde_json::json;
use support::*;

#[test]
fn shared_answers_keep_counts_membership_and_replica_provenance() {
    let source = read(
        fixture("me.json"),
        vec![fixture("team-snapshot-local.json")],
    )
    .unwrap();
    let data = InboxData::from_snapshot(&account(), source, root_title).unwrap();
    assert_eq!(data.rows().len(), 2);
    assert_eq!(data.waiting_people(), 1);
    assert_eq!(data.rows()[0].title(), "Make a key?");
    assert_eq!(data.rows()[0].post_count(), Some(1));
    let replica = fixture("team-snapshot-replica.json");
    let source = read(fixture("me-member.json"), vec![replica.clone()]).unwrap();
    let key = AccountKey::new(
        "https://member.example.com",
        source.me().account.id.as_str(),
    )
    .unwrap();
    let data = InboxData::from_snapshot(&key, source, root_title).unwrap();
    let source = &data.snapshot().teams()[0].source;
    assert_eq!(source.known_kind(), SourceKind::Replica);
    assert_eq!(
        source.fetched_at.as_deref(),
        replica["source"]["fetchedAt"].as_str()
    );
    assert_eq!(
        source.tried_at.as_deref(),
        replica["source"]["triedAt"].as_str()
    );
    assert_eq!(source.error.as_deref(), replica["source"]["error"].as_str());
}

#[test]
fn root_changes_have_no_team_author_or_request_reply() {
    let source = read(fixture("me-root-changes.json"), vec![]).unwrap();
    let inbox = complete(&Inbox::new(account()), source);
    assert_eq!(inbox.group_count(Group::Signature), Some(3));
    let row = inbox.visible().unwrap()[0];
    assert!(matches!(row.content, Content::RootChange(_)));
    assert!(row.key.team().is_none());
    assert!(row.author.is_none());
    assert!(row.author_label.is_none());
    assert_eq!(row.post_count(), None);
    assert!(!inbox.has_new_reply(&row.key));
    assert_eq!(
        inbox
            .with_filters(
                inbox
                    .filters()
                    .toggle_scope(Scope::Org(row.key.org().clone()))
            )
            .visible()
            .unwrap()
            .len(),
        3
    );
    let request = loaded(vec![team("acme", "app", "Request", vec![])]);
    let author = request.visible().unwrap()[0].author.clone().unwrap();
    let filters = inbox.filters().toggle_author(author);
    assert!(inbox.with_filters(filters).visible().unwrap().is_empty());
}

#[test]
fn root_changes_validate_org_and_unique_identity_before_replacing_data() {
    let me = fixture("me-root-changes.json");
    for changes in [
        json!([me["rootChanges"][0], me["rootChanges"][0]]),
        json!([overlay(&me["rootChanges"][0], json!({"org":"absent"}))]),
    ] {
        let source = read(overlay(&me, json!({"rootChanges":changes})), vec![]).unwrap();
        let inbox = complete(&Inbox::new(account()), source);
        assert_eq!(inbox.status(), ReadStatus::Failed(Error::InvalidResponse));
        assert!(inbox.visible().is_none());
    }
}

#[test]
fn guest_shapes_never_add_root_changes_to_the_inbox() {
    for guest in [
        json!(null),
        json!({}),
        json!({"org":"acme", "member":"alice"}),
    ] {
        let me = overlay(&fixture("me-root-changes.json"), json!({"guest":guest}));
        let data =
            InboxData::from_snapshot(&account(), read(me, vec![]).unwrap(), root_title).unwrap();
        assert!(data.rows().is_empty());
        assert!(data.snapshot().me().is_guest);
    }
}

#[test]
fn unknown_kinds_are_read_as_decisions_without_changing_the_request() {
    let original = team("acme", "app", "Future", vec![]);
    let changed = overlay(
        &original,
        json!({"view":overlay(&original["view"], json!({"requests":[overlay(&original["view"]["requests"][0], json!({"kind":"futureKind", "answerWith":{"kind":"futureAnswer", "target":"opaque"}}))]}))}),
    );
    let inbox = loaded(vec![changed]);
    let row = inbox.visible().unwrap()[0];
    assert_eq!(row.group, Group::Decision);
    let Content::Request(request) = &row.content else {
        panic!("request was not retained");
    };
    assert!(!request.is_known_kind());
    assert_eq!(request.answer_with.kind, "futureAnswer");
    assert_eq!(request.answer_with.target, "opaque");
}

#[test]
fn only_the_nodes_mine_and_owner_waiting_requests_become_rows() {
    let original = fixture("team-snapshot-local.json");
    for (mine, waiting, expected) in [
        (json!([]), "owner", 0),
        (json!(["r-1"]), "team", 0),
        (json!(["r-1"]), "future", 0),
        (json!(["r-1"]), "owner", 1),
    ] {
        let changed = overlay(
            &original,
            json!({"mine":mine, "view":overlay(&original["view"], json!({"requests":[overlay(&original["view"]["requests"][0], json!({"waiting":waiting}))]}))}),
        );
        let data = InboxData::from_snapshot(
            &account(),
            read(fixture("me.json"), vec![changed]).unwrap(),
            root_title,
        )
        .unwrap();
        assert_eq!(data.rows().len(), expected);
    }
}

#[test]
fn account_identity_is_canonical_and_never_comes_from_labels() {
    assert_eq!(
        account(),
        AccountKey::new("https://HOME.example.com:443/", "alice").unwrap()
    );
    assert_ne!(
        account(),
        AccountKey::new("https://other.example.com", "alice").unwrap()
    );
    assert_ne!(
        account(),
        AccountKey::new("https://home.example.com", "bob").unwrap()
    );
    assert_eq!(account().origin(), "https://home.example.com");
    for origin in [
        "https://home.example.com/path",
        "https://home.example.com/?q=x",
        "https://home.example.com/#x",
        "https://name:password@example.com",
        "https://alice@example.com",
        "http://example.com",
        "file:///example",
        " https://example.com",
    ] {
        assert!(AccountKey::new(origin, "alice").is_err());
    }
    for id in ["0", "alice-1", &"a".repeat(40)] {
        assert!(AccountKey::new("http://127.0.0.1:4700", id).is_ok());
    }
    for id in [
        "",
        "a\nb",
        "Alice",
        "a b",
        "-alice",
        "アカウント",
        &"a".repeat(41),
    ] {
        assert!(AccountKey::new("https://example.com", id).is_err());
    }
}

#[test]
fn filters_and_open_keys_from_another_home_node_match_nothing() {
    let initial = loaded(vec![team("acme", "app", "Title", vec![])]);
    let key = initial.visible().unwrap()[0].key.clone();
    let other = AccountKey::new("https://other.example.com", "alice").unwrap();
    let other = complete(
        &initial.switch_account(other),
        snapshot(vec![team("acme", "app", "Title", vec![])]),
    );
    assert!(other.open(&key).selected().is_none());
    assert_eq!(
        other
            .with_filters(other.filters().toggle_scope(Scope::Org(key.org().clone())))
            .visible()
            .unwrap()
            .len(),
        0
    );
}

#[test]
fn author_labels_come_from_the_matching_team() {
    let teams = [("app", "First author"), ("other", "Second author")].map(|(id, label)| {
        let source = team("acme", id, "Title", vec![]);
        overlay(
            &source,
            json!({"view":overlay(&source["view"], json!({
                "people":[{"id":"lead", "label":label}]
            }))}),
        )
    });
    let inbox = loaded(teams.into());
    let rows = inbox.visible().unwrap();
    assert_eq!(rows[0].author_label.as_deref(), Some("First author"));
    assert_eq!(rows[1].author_label.as_deref(), Some("Second author"));
    assert_ne!(rows[0].author, rows[1].author);
}

#[test]
fn missing_author_labels_fall_back_to_the_runtime_name() {
    let source = team("acme", "app", "Title", vec![]);
    let changed = overlay(
        &source,
        json!({"view":overlay(&source["view"], json!({"people":[]}))}),
    );
    let inbox = loaded(vec![changed]);
    assert_eq!(
        inbox.visible().unwrap()[0].author_label.as_deref(),
        Some("lead")
    );
}
