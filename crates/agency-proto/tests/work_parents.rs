//! A work item's chain of parents and its priorities (`WorkItem.parents`, `priority`, `effectivePriority`): what the
//! wire holds, and the chain a node keeps (`TeamView::settled`), which ends where the links loop.
use agency_proto::tickets::Priority;
use agency_proto::view::{WorkItem, WorkStatus};
use agency_proto::work_parents::{settled_parents, ChildCount, ParentItem, MAX_PARENTS};
use agency_proto::TeamView;
use proptest::prelude::*;
use serde_json::{json, Value};

const SAMPLE: &str = include_str!("../../../testdata/teamview.sample.json");

fn parent(reference: &str) -> ParentItem {
    ParentItem::new(reference, format!("Title of {reference}"))
}

fn refs(parents: &[ParentItem]) -> Vec<&str> {
    parents.iter().map(|one| one.reference.as_str()).collect()
}

/// The sample view with its first work item, `app#12`, under `parents`.
fn view_with(parents: Vec<ParentItem>) -> TeamView {
    let mut view: TeamView = serde_json::from_str(SAMPLE).unwrap();
    view.work[0].parents = parents;
    view
}

fn kept_parents(parents: Vec<ParentItem>) -> Vec<ParentItem> {
    let (view, _) = view_with(parents).settled();
    view.check_limits().unwrap();
    view.work[0].parents.clone()
}

#[test]
fn a_chain_of_three_levels_is_kept_nearest_first_and_top_most_last() {
    let chain = vec![parent("app#10"), parent("app#3"), parent("app#1")];
    assert_eq!(kept_parents(chain.clone()), chain);
}

#[test]
fn an_item_with_no_parent_has_no_parents_on_the_wire() {
    let item = &view_with(vec![]).work[0];
    let wire = serde_json::to_value(item).unwrap();
    assert_eq!(wire.get("parents"), None, "{wire}");
    assert_eq!(kept_parents(vec![]), vec![]);
}

#[test]
fn a_loop_in_the_links_ends_the_chain_where_it_closes() {
    let back_to_a_parent = vec![
        parent("app#10"),
        parent("app#3"),
        parent("app#10"),
        parent("app#3"),
    ];
    assert_eq!(refs(&kept_parents(back_to_a_parent)), ["app#10", "app#3"]);
    let back_to_itself = vec![parent("app#10"), parent("app#12"), parent("app#1")];
    assert_eq!(refs(&kept_parents(back_to_itself)), ["app#10"]);
}

#[test]
fn a_chain_longer_than_the_limit_keeps_its_nearest_parents() {
    let long: Vec<_> = (0..MAX_PARENTS + 5)
        .map(|n| parent(&format!("app#{}", 1000 + n)))
        .collect();
    let kept = kept_parents(long.clone());
    assert_eq!(kept, long[..MAX_PARENTS]);
}

#[test]
fn a_parent_beyond_the_text_limits_fails_the_view() {
    let long_title = ParentItem {
        title: "a".repeat(201),
        ..parent("app#10")
    };
    let (view, _) = view_with(vec![long_title]).settled();
    assert!(view
        .check_limits()
        .unwrap_err()
        .contains("a parent's title"));
    let long_ref = parent(&"a".repeat(201));
    let (view, _) = view_with(vec![long_ref]).settled();
    assert!(view.check_limits().unwrap_err().contains("a parent's ref"));
    let long_assignee = ParentItem {
        assignee: Some("a".repeat(201)),
        ..parent("app#10")
    };
    let (view, _) = view_with(vec![long_assignee]).settled();
    assert!(view
        .check_limits()
        .unwrap_err()
        .contains("a parent's assignee"));
}

#[test]
fn what_the_board_says_of_a_parent_is_passed_on_and_what_it_does_not_say_is_left_out() {
    let wire = json!([
        {
            "ref": "app#10", "title": "Persistent sessions", "status": "inProgress", "assignee": "alice",
            "effectivePriority": "high", "children": { "total": 3, "done": 1 }
        },
        { "ref": "app#1", "title": "Accounts", "priority": "high", "effectivePriority": "high" }
    ]);
    let read: Vec<ParentItem> = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(
        read,
        [
            ParentItem {
                status: Some(WorkStatus::InProgress),
                assignee: Some("alice".into()),
                effective_priority: Some(Priority::High),
                children: Some(ChildCount { total: 3, done: 1 }),
                ..ParentItem::new("app#10", "Persistent sessions")
            },
            ParentItem {
                priority: Some(Priority::High),
                effective_priority: Some(Priority::High),
                ..ParentItem::new("app#1", "Accounts")
            }
        ]
    );
    let (kept, _) = view_with(read).settled();
    assert_eq!(serde_json::to_value(&kept.work[0].parents).unwrap(), wire);
    let bare = json!({ "ref": "app#1", "title": "Accounts" });
    assert_eq!(
        serde_json::to_value(ParentItem::new("app#1", "Accounts")).unwrap(),
        bare
    );
}

#[test]
fn a_priority_inherited_from_a_grandparent_is_passed_on_as_the_runtime_gave_it() {
    let wire = json!({
        "ref": "app#12", "title": "Store sessions in the database", "status": "inProgress",
        "parents": [{ "ref": "app#10", "title": "Persistent sessions" }, { "ref": "app#1", "title": "Accounts" }],
        "effectivePriority": "high"
    });
    let item: WorkItem = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(item.priority, None, "it has no priority of its own");
    assert_eq!(item.effective_priority, Some(Priority::High));
    assert_eq!(refs(&item.parents), ["app#10", "app#1"]);
    let mut view: TeamView = serde_json::from_str(SAMPLE).unwrap();
    view.work[0] = item;
    let (kept, _) = view.settled();
    assert_eq!(serde_json::to_value(&kept.work[0]).unwrap(), wire);
}

#[test]
fn the_sample_shows_parents_and_priorities_on_two_items_and_leaves_them_out_of_the_rest() {
    let view: Value = serde_json::from_str(SAMPLE).unwrap();
    let read: TeamView = serde_json::from_value(view.clone()).unwrap();
    assert_eq!(serde_json::to_value(&read).unwrap(), view);
    let item = |reference: &str| {
        read.work
            .iter()
            .find(|one| one.reference == reference)
            .unwrap()
    };
    let inherited = item("app#12");
    assert_eq!(
        refs(&inherited.parents),
        ["app#10", "app#2"],
        "a chain, nearest first"
    );
    assert_eq!(inherited.priority, None);
    assert_eq!(
        inherited.effective_priority,
        Some(Priority::High),
        "from a parent"
    );
    let own = item("app#14");
    assert_eq!(refs(&own.parents), ["app#10"]);
    assert_eq!(
        (own.priority, own.effective_priority),
        (Some(Priority::Low), Some(Priority::Low))
    );
    for reference in ["app#15", "app#11", "app#9"] {
        let bare = item(reference);
        assert!(
            bare.parents.is_empty() && bare.priority.is_none() && bare.effective_priority.is_none(),
            "{reference}"
        );
    }
    let (kept, _) = read.settled();
    assert_eq!(
        serde_json::to_value(&kept).unwrap(),
        view,
        "a node keeps the sample's chains as they are"
    );
}

fn chain() -> impl Strategy<Value = (String, Vec<ParentItem>)> {
    // Few references, so that repeats and the item's own reference come often.
    let reference = prop::sample::select(vec!["a", "b", "c", "d", "e", "f"]);
    let parents = prop::collection::vec(reference.clone().prop_map(parent), 0..12);
    (reference.prop_map(String::from), parents)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2048))]

    /// Whatever the runtime sends, the kept chain is the start of it, up to the first reference that repeats or names
    /// the item itself: each parent once, never the item, and nothing reordered.
    #[test]
    fn the_kept_chain_is_the_longest_start_without_a_repeat((own, parents) in chain()) {
        let kept = settled_parents(&own, parents.clone());
        prop_assert_eq!(&parents[..kept.len()], &kept[..]);
        let mut seen = vec![own.as_str()];
        for one in &kept {
            prop_assert!(!seen.contains(&one.reference.as_str()));
            seen.push(&one.reference);
        }
        if let Some(next) = parents.get(kept.len()) {
            prop_assert!(seen.contains(&next.reference.as_str()), "the chain ends only at a repeat");
        }
    }
}
