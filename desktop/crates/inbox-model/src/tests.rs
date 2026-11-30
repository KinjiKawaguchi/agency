use super::*;

fn ready() -> Inbox {
    Inbox::new(ReadState::Ready(requests()))
}

#[test]
fn search_reads_posts_and_returns_a_matching_unicode_excerpt() {
    let inbox = ready().with_filters(Filters::default().with_query("日本語"));
    let rows = inbox.visible();
    assert_eq!(
        rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
        ["request-0"]
    );
    let excerpt = matching_excerpt(rows[0], "日本語");
    assert!(excerpt.contains("日本語"));
    let ranges = highlights(&excerpt, "日本語");
    assert_eq!(&excerpt[ranges[0].clone()], "日本語");
    assert_eq!(
        highlights("École [a]", "éCOLE"),
        std::slice::from_ref(&(0..6))
    );
    assert_eq!(
        highlights("École [a]", "[a]"),
        std::slice::from_ref(&(7..10))
    );
}

#[test]
fn combined_filters_intersect_while_multiple_values_are_unioned() {
    let filters = Filters::default()
        .toggle_scope(Scope::Org("Acme".into()))
        .toggle_author("Alice".into())
        .with_query("captioning");
    let inbox = ready().with_filters(filters.clone());
    assert_eq!(inbox.visible().len(), 1);
    assert_eq!(inbox.visible()[0].id, "request-0");
    assert!(
        ready()
            .with_filters(
                filters
                    .toggle_author("Alice".into())
                    .toggle_author("Bob".into())
            )
            .visible()
            .is_empty()
    );
    let filters = Filters::default()
        .toggle_scope(Scope::Team("Acme".into(), "Research".into()))
        .toggle_scope(Scope::Team("Acme".into(), "Operations".into()));
    assert_eq!(ready().with_filters(filters).visible().len(), 40);
    let filters = Filters::default()
        .toggle_scope(Scope::Org("Example".into()))
        .with_query("captioning");
    assert!(ready().with_filters(filters).visible().is_empty());
}

#[test]
fn search_expands_groups_without_losing_the_previous_collapsed_state() {
    let collapsed = ready().toggle_group(Kind::Decision);
    assert!(!collapsed.expanded(Kind::Decision));
    let searched = collapsed.with_filters(collapsed.filters.with_query("captioning"));
    assert!(searched.expanded(Kind::Decision));
    assert!(
        !searched
            .with_filters(Filters::default())
            .expanded(Kind::Decision)
    );
}

#[test]
fn opening_acknowledges_only_the_opened_request() {
    let inbox = ready();
    let rows = inbox.visible();
    assert!(inbox.has_new_reply(rows[0]));
    assert!(inbox.has_new_reply(rows[4]));
    let opened = inbox.open("request-0");
    assert!(!opened.has_new_reply(rows[0]));
    assert!(opened.has_new_reply(rows[4]));
    assert_eq!(opened.selected_request().unwrap().id, "request-0");
    assert!(inbox.open("missing").selected.is_none());
}

#[test]
fn selection_survives_filtering_but_not_a_successful_read_that_removes_it() {
    let opened = ready().open("request-4");
    let hidden = opened.with_filters(Filters::default().with_query("日本語"));
    assert!(hidden.selected_request().is_none());
    assert_eq!(
        hidden
            .with_filters(Filters::default())
            .selected_request()
            .unwrap()
            .id,
        "request-4"
    );
    let commented = opened.with_read(ReadState::Ready(
        requests()
            .into_iter()
            .filter(|row| row.id != "request-4")
            .collect(),
    ));
    assert!(matches!(commented.read, ReadState::Ready(_)));
    assert!(commented.selected.is_none());
    assert!(
        commented
            .with_read(ReadState::Ready(requests()))
            .selected
            .is_none()
    );
}

#[test]
fn loading_failure_and_successful_empty_stay_distinct() {
    let loading = Inbox::new(ReadState::Loading);
    let failed = loading.with_read(ReadState::Failed("Read failed".into()));
    assert!(matches!(failed.read, ReadState::Failed(_)));
    let empty = failed.with_read(ReadState::Ready(Vec::new()));
    assert_eq!(empty.read, ReadState::Ready(Vec::new()));
    assert_eq!(loading.read, ReadState::Loading);
}

#[test]
fn keyboard_navigation_follows_group_order_and_skips_collapsed_groups() {
    let inbox = ready().open("request-0").step(true);
    assert_eq!(inbox.selected.as_deref(), Some("request-3"));
    assert_eq!(inbox.step(false).selected.as_deref(), Some("request-0"));
    let collapsed = ready().toggle_group(Kind::Decision).step(true);
    assert_eq!(collapsed.selected.as_deref(), Some("request-1"));
}
