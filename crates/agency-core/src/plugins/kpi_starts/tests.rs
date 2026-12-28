use super::*;

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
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

/// The starts after the links were, in turn, what is given, each with the KPI having so many numbers.
fn after(changes: &[(Option<&KeptSource>, Option<&KeptSource>, usize)]) -> LinkStarts {
    changes
        .iter()
        .fold(LinkStarts::default(), |starts, (before, after, entries)| {
            starts.relinked(*before, *after, *entries)
        })
}

#[test]
fn a_first_link_takes_no_number_that_was_there_before_it() {
    let app = link("app", "deps");
    let starts = after(&[(None, Some(&app), 3)]);
    assert_eq!(starts.of_link(&app), CountedFrom::After(3));
}

#[test]
fn a_link_with_no_start_kept_takes_every_number_of_its_plugin() {
    let app = link("app", "deps");
    assert_eq!(LinkStarts::default().of_link(&app), CountedFrom::After(0));
}

#[test]
fn a_link_moved_to_another_attachment_takes_only_what_is_entered_from_then_on() {
    let (app, web) = (link("app", "deps"), link("web", "deps"));
    let starts = after(&[(None, Some(&app), 0), (Some(&app), Some(&web), 4)]);
    assert_eq!(starts.of_link(&web), CountedFrom::After(4));
    assert_eq!(starts.of_link(&app), CountedFrom::Nothing);
}

#[test]
fn a_link_to_another_plugin_of_the_unit_is_another_attachment() {
    let (deps, audit) = (link("app", "deps"), link("app", "audit"));
    let starts = after(&[(Some(&deps), Some(&audit), 2)]);
    assert_eq!(starts.of_link(&audit), CountedFrom::After(2));
}

/// A link that stood before the starts were kept has its numbers from the first on, also after it is taken away and
/// made again.
#[test]
fn unlinking_keeps_whose_the_numbers_were() {
    let (app, web) = (link("app", "deps"), link("web", "deps"));
    let back = after(&[(Some(&app), None, 2), (None, Some(&app), 5)]);
    assert_eq!(back.of_link(&app), CountedFrom::After(0));
    let moved = after(&[(Some(&app), None, 2), (None, Some(&web), 5)]);
    assert_eq!(moved.of_link(&web), CountedFrom::After(5));
}

#[test]
fn the_same_link_made_again_keeps_its_start() {
    let (app, web) = (link("app", "deps"), link("web", "deps"));
    let starts = after(&[(Some(&app), Some(&web), 2), (Some(&web), Some(&web), 7)]);
    assert_eq!(starts.of_link(&web), CountedFrom::After(2));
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
        (Some(&app), Some(&web), 2),
        (Some(&other), Some(&other_moved), 3),
    ]);
    assert_eq!(starts.of_link(&web), CountedFrom::After(2));
    assert_eq!(starts.of_link(&other_moved), CountedFrom::After(3));
}

#[test]
fn nothing_to_link_or_unlink_changes_nothing() {
    assert_eq!(after(&[(None, None, 1)]), LinkStarts::default());
}

/// The start is written before the link: when the second write did not come, the old link stands and its reads go on
/// entering numbers. The move made again must count from its own time, not from that of the try that failed.
#[test]
fn a_move_tried_again_after_its_link_was_not_written_counts_from_the_second_try() {
    let (app, web) = (link("app", "deps"), link("web", "deps"));
    let starts = after(&[(Some(&app), Some(&web), 1), (Some(&app), Some(&web), 3)]);
    assert_eq!(starts.of_link(&web), CountedFrom::After(3));
}

#[test]
fn a_link_removed_after_a_move_that_was_not_written_gives_the_next_one_nothing_of_its_own() {
    let (app, web) = (link("app", "deps"), link("web", "deps"));
    let starts = after(&[
        (Some(&app), Some(&web), 1),
        (Some(&app), None, 2),
        (None, Some(&web), 3),
    ]);
    assert_eq!(starts.of_link(&web), CountedFrom::After(3));
}
