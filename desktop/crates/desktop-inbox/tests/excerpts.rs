mod support;
use desktop_inbox::{Filters, highlights};
use support::*;

#[test]
fn long_excerpts_bound_characters_and_report_both_cut_edges() {
    let text = format!("{}needle{}", "前".repeat(100), "後".repeat(300));
    let inbox = loaded(vec![team("acme", "app", "Title", vec![post(&text, None)])]);
    let filters = Filters::default().with_query("needle");
    let excerpt = filters.excerpt(inbox.visible().unwrap()[0]).unwrap();
    assert!(excerpt.cut_before);
    assert!(excerpt.cut_after);
    assert_eq!(excerpt.text.chars().count(), 200);
    assert_eq!(
        excerpt.text,
        format!("{}needle{}", "前".repeat(40), "後".repeat(154))
    );
    let short = loaded(vec![team(
        "acme",
        "app",
        "Title",
        vec![post("needle", None)],
    )]);
    let excerpt = filters.excerpt(short.visible().unwrap()[0]).unwrap();
    assert!(!excerpt.cut_before);
    assert!(!excerpt.cut_after);
    assert_eq!(excerpt.text, "needle");
}

#[test]
fn highlights_bound_the_query_without_a_filter() {
    let text = "界".repeat(160);
    let query = format!("{text}X");
    assert_eq!(highlights(&text, &query), vec![0..text.len()]);
}
