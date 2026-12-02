mod support;
use desktop_inbox::{Filters, Inbox, ReadStatus};
use serde_json::json;
use support::*;

#[test]
fn supplied_root_titles_are_used_for_display_and_search() {
    let me = fixture("me-root-changes.json");
    for kind in [
        "addMember",
        "addDevice",
        "removeDevice",
        "claimSeat",
        "setAim",
        "clearAim",
        "future",
    ] {
        let change = overlay(
            &me["rootChanges"][0],
            json!({"kind":kind, "device":"device-1"}),
        );
        let source = read(overlay(&me, json!({"rootChanges":[change]})), vec![]).unwrap();
        let (loading, token) = Inbox::new(account()).begin_refresh();
        // Synthetic shell words exercise the boundary, not a second translation catalog.
        let expected = if kind == "future" {
            change["what"].as_str().unwrap().to_owned()
        } else {
            format!("署名 {kind} carol Carol device-1")
        };
        let ready = loading.finish_refresh(&token, Ok(source), |root| {
            assert_eq!(root.kind, kind);
            if root.kind == "future" {
                root.what.clone()
            } else {
                format!(
                    "署名 {} {} {} {}",
                    root.kind,
                    root.member,
                    root.label.as_deref().unwrap(),
                    root.device.as_deref().unwrap()
                )
            }
        });
        assert_eq!(ready.visible().unwrap()[0].title(), expected);
        let searched = ready.with_filters(Filters::default().with_query(&expected));
        assert_eq!(searched.visible().unwrap().len(), 1);
        if kind != "future" {
            let english =
                ready.with_filters(Filters::default().with_query(change["what"].as_str().unwrap()));
            assert!(english.visible().unwrap().is_empty());
        }
    }
}

#[test]
fn language_changes_reword_retained_data_and_reconcile_selection() {
    let source = read(fixture("me-root-changes.json"), vec![]).unwrap();
    let initial = complete(&Inbox::new(account()), source);
    let key = initial.visible().unwrap()[0].key.clone();
    let selected = initial
        .open(&key)
        .with_filters(Filters::default().with_query("Signature"));
    let changed = selected.with_root_titles(|root| format!("署名 {}", root.id));
    assert_eq!(changed.status(), ReadStatus::Ready);
    assert_eq!(changed.data().unwrap().rows().len(), 3);
    assert!(changed.visible().unwrap().is_empty());
    assert!(changed.selected().is_none());
    let searched = changed.with_filters(Filters::default().with_query("署名 c1"));
    assert_eq!(searched.visible().unwrap().len(), 1);
    assert_eq!(searched.visible().unwrap()[0].key, key);
    assert_eq!(searched.visible().unwrap()[0].title(), "署名 c1");
    assert!(searched.selected().is_none());
}
