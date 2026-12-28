use super::*;

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn at(raw: &str) -> Timestamp {
    Timestamp::parse(raw).unwrap()
}

fn link(unit: &str, plugin: &str) -> KeptSource {
    KeptSource {
        org: id("acme"),
        kpi: id("open-work"),
        unit: id(unit),
        plugin: id(plugin),
        output: id("open"),
    }
}

const FIRST: &str = "2026-11-01T00:00:00Z";
const SECOND: &str = "2026-11-02T00:00:00Z";
const THIRD: &str = "2026-11-03T00:00:00Z";

/// The starts after the links were, in turn, what is given, each at its time.
fn after(changes: &[(Option<&KeptSource>, Option<&KeptSource>, &str)]) -> LinkStarts {
    changes
        .iter()
        .fold(LinkStarts::default(), |starts, (before, after, now)| {
            starts.relinked(*before, *after, &at(now))
        })
}

#[test]
fn a_first_link_takes_every_number_of_its_plugin() {
    let app = link("app", "deps");
    let starts = after(&[(None, Some(&app), FIRST)]);
    assert_eq!(starts.of_link(&app), CountedFrom::All);
}

#[test]
fn a_link_moved_to_another_attachment_takes_only_what_is_entered_from_then_on() {
    let (app, web) = (link("app", "deps"), link("web", "deps"));
    let starts = after(&[(None, Some(&app), FIRST), (Some(&app), Some(&web), SECOND)]);
    assert_eq!(starts.of_link(&web), CountedFrom::Since(&at(SECOND)));
    assert_eq!(starts.of_link(&app), CountedFrom::Nothing);
}

#[test]
fn a_link_to_another_plugin_of_the_unit_is_another_attachment() {
    let (deps, audit) = (link("app", "deps"), link("app", "audit"));
    let starts = after(&[(Some(&deps), Some(&audit), SECOND)]);
    assert_eq!(starts.of_link(&audit), CountedFrom::Since(&at(SECOND)));
}

#[test]
fn unlinking_keeps_whose_the_numbers_were() {
    let (app, web) = (link("app", "deps"), link("web", "deps"));
    let back = after(&[(Some(&app), None, FIRST), (None, Some(&app), SECOND)]);
    assert_eq!(back.of_link(&app), CountedFrom::All);
    let moved = after(&[(Some(&app), None, FIRST), (None, Some(&web), SECOND)]);
    assert_eq!(moved.of_link(&web), CountedFrom::Since(&at(SECOND)));
}

#[test]
fn the_same_link_made_again_keeps_its_start() {
    let (app, web) = (link("app", "deps"), link("web", "deps"));
    let starts = after(&[
        (Some(&app), Some(&web), SECOND),
        (Some(&web), Some(&web), THIRD),
    ]);
    assert_eq!(starts.of_link(&web), CountedFrom::Since(&at(SECOND)));
}

#[test]
fn the_start_of_another_kpi_is_left_alone() {
    let (app, web) = (link("app", "deps"), link("web", "deps"));
    let other = KeptSource {
        kpi: id("revenue"),
        ..link("app", "deps")
    };
    let other_moved = KeptSource {
        kpi: id("revenue"),
        ..link("web", "deps")
    };
    let starts = after(&[
        (Some(&app), Some(&web), SECOND),
        (Some(&other), Some(&other_moved), THIRD),
    ]);
    assert_eq!(starts.of_link(&web), CountedFrom::Since(&at(SECOND)));
    assert_eq!(starts.of_link(&other_moved), CountedFrom::Since(&at(THIRD)));
}

#[test]
fn nothing_to_link_or_unlink_changes_nothing() {
    assert_eq!(after(&[(None, None, FIRST)]), LinkStarts::default());
}
