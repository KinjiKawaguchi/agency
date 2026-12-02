mod support;
use desktop_inbox::{Filters, Group, Scope, highlights};
use serde_json::json;
use support::*;

#[test]
fn filters_use_scoped_keys_with_or_within_and_between_sets() {
    let inbox = loaded(vec![
        team("acme", "app", "Needle", vec![]),
        team("acme", "other", "Needle", vec![]),
        team("other", "app", "Third", vec![]),
    ]);
    let rows = inbox.visible().unwrap();
    let first = rows[0];
    let second = rows[1];
    let third = rows[2];
    assert_eq!(first.author_label, second.author_label);
    assert_eq!(first.team_label, third.team_label);
    let one = Filters::default().toggle_scope(Scope::Team(first.key.team().unwrap().clone()));
    assert_eq!(inbox.with_filters(one.clone()).visible().unwrap().len(), 1);
    let two = one.toggle_scope(Scope::Team(second.key.team().unwrap().clone()));
    assert_eq!(inbox.with_filters(two.clone()).visible().unwrap().len(), 2);
    let authors = two
        .toggle_author(first.author.clone().unwrap())
        .toggle_author(third.author.clone().unwrap());
    let narrowed = inbox.with_filters(authors.clone());
    assert_eq!(narrowed.visible().unwrap().len(), 1);
    assert_eq!(narrowed.visible().unwrap()[0].key, first.key);
    assert_eq!(
        inbox
            .with_filters(authors.with_query("absent"))
            .visible()
            .unwrap()
            .len(),
        0
    );
    let org = Filters::default().toggle_scope(Scope::Org(first.key.org().clone()));
    assert_eq!(inbox.with_filters(org).visible().unwrap().len(), 2);
    assert_eq!(narrowed.clear_filters().visible().unwrap().len(), 3);
}

#[test]
fn renaming_labels_does_not_change_filter_or_selection_identity() {
    let original = team("acme", "app", "Title", vec![]);
    let inbox = loaded(vec![original.clone()]);
    let row = &inbox.visible().unwrap()[0];
    let key = row.key.clone();
    let filters = Filters::default()
        .toggle_scope(Scope::Team(key.team().unwrap().clone()))
        .toggle_author(row.author.clone().unwrap());
    let changed = overlay(
        &original,
        json!({"view":overlay(&original["view"], json!({
            "label":"Renamed team", "people":[{"id":"lead", "label":"Renamed author"}]
        }))}),
    );
    let me = overlay(
        &me_for(std::slice::from_ref(&changed)),
        json!({"orgs":[{"id":"acme", "label":"Renamed org", "teams":[{"id":"app", "label":"Renamed team"}]}]}),
    );
    let updated = complete(
        &inbox.open(&key).with_filters(filters),
        read(me, vec![changed]).unwrap(),
    );
    assert_eq!(updated.visible().unwrap().len(), 1);
    let selected = updated.selected().unwrap();
    assert_eq!(selected.key, key);
    assert_eq!(selected.org_label, "Renamed org");
    assert_eq!(selected.author_label.as_deref(), Some("Renamed author"));
}

#[test]
fn search_reads_all_plain_content_and_returns_unicode_post_matches() {
    let inbox = searchable_inbox();
    for query in [
        "TITLE",
        "context",
        "document",
        "option",
        "detail",
        "acme",
        "app",
        "Shared org",
        "Shared team",
        "Shared author",
        "lead",
        "CAFÉ",
        "日本語",
        "[x]",
    ] {
        assert_eq!(
            inbox
                .with_filters(Filters::default().with_query(query))
                .visible()
                .unwrap()
                .len(),
            1,
            "{query}"
        );
    }
    assert_eq!(
        inbox
            .with_filters(Filters::default().with_query(".*"))
            .visible()
            .unwrap()
            .len(),
        0
    );
    let filters = Filters::default().with_query("CAFÉ");
    let excerpt = filters.excerpt(inbox.visible().unwrap()[0]).unwrap();
    assert_eq!(excerpt.post, Some(1));
    assert!(excerpt.text.starts_with("New"));
    let ranges = highlights(&excerpt.text, "CAFÉ");
    assert_eq!(&excerpt.text[ranges[0].clone()], "café");
    assert_eq!(highlights("İstanbul 日本語", "日本語"), vec![10..19]);
}

#[test]
fn search_expands_without_overwriting_collapsed_groups_or_counts() {
    let inbox = loaded(vec![team("acme", "app", "Title", vec![])]).toggle_group(Group::Question);
    assert!(!inbox.expanded(Group::Question));
    assert_eq!(inbox.group_count(Group::Question), Some(1));
    let searched = inbox.with_filters(inbox.filters().with_query("Title"));
    assert!(searched.expanded(Group::Question));
    assert_eq!(searched.group_count(Group::Question), Some(1));
    assert!(!searched.clear_filters().expanded(Group::Question));
    let none = searched.with_filters(searched.filters().with_group(Some(Group::Decision)));
    assert_eq!(none.group_count(Group::Question), Some(0));
    assert_eq!(none.data().unwrap().rows().len(), 1);
}

#[test]
fn conditions_toggle_individually_and_bound_the_query_by_characters() {
    let inbox = loaded(vec![team("acme", "app", "Title", vec![])]);
    let row = inbox.visible().unwrap()[0];
    let scope = Scope::Org(row.key.org().clone());
    let author = row.author.clone().unwrap();
    let filters = Filters::default()
        .with_query(&"界".repeat(200))
        .toggle_scope(scope.clone())
        .toggle_author(author.clone())
        .with_group(Some(Group::Question));
    assert_eq!(filters.query().chars().count(), 160);
    assert_eq!(filters.count(), 4);
    let removed = filters
        .toggle_scope(scope)
        .toggle_author(author)
        .with_group(None)
        .with_query("   ");
    assert_eq!(removed.count(), 0);
    assert!(removed.scopes().is_empty());
    assert!(removed.authors().is_empty());
}

fn searchable_inbox() -> desktop_inbox::Inbox {
    let original = team(
        "acme",
        "app",
        "Title term",
        vec![
            post("Old café [x] 日本語", None),
            post("New café [x] 日本語", None),
        ],
    );
    let req = overlay(
        &original["view"]["requests"][0],
        json!({"context":"Context term", "document":"Document term", "options":[{"key":"yes", "text":"Option term", "detail":"Detail term", "isRecommended":true}]}),
    );
    let source = overlay(
        &original,
        json!({"view":overlay(&original["view"], json!({"requests":[req]}))}),
    );
    loaded(vec![source])
}
