//! The lines `agency status` prints about the app releases this node has seen, and the floor its owner set
//! (`oldestApp`), so the owner reads one beside the other when choosing the floor.
use agency_core::app_floor::AppFloor;
use agency_core::clients_seen::{seen, ClientsSeen};
use agency_core::deprecated_handoffs::{counted, DeprecatedHandoffs};
use agency_core::Node;
use agency_proto::client_version::Platform;

pub fn seen_lines(node: &Node) -> Vec<String> {
    lines(&seen(node), &node.config().oldest_app)
        .into_iter()
        .chain(deprecated_handoff_line(counted(node).as_ref()))
        .collect()
}

/// How often the deprecated form of the app handoff was used since the node began to count; nothing for a node that
/// has not begun, since it then says nothing of the form.
fn deprecated_handoff_line(counted: Option<&DeprecatedHandoffs>) -> Option<String> {
    counted.map(|one| format!("Deprecated app handoffs: {} since {}", one.count, one.since))
}

fn floor_line(floor: &AppFloor) -> Option<String> {
    if let Err(wrong) = floor.check() {
        return Some(format!(
            "Oldest app served: none told to the apps, since {wrong}"
        ));
    }
    let named: Vec<String> = Platform::ALL
        .into_iter()
        .map(Platform::name)
        .filter_map(|platform| {
            floor
                .of(platform)
                .map(|oldest| format!("{platform} {oldest}"))
        })
        .collect();
    (!named.is_empty()).then(|| format!("Oldest app served (oldestApp): {}", named.join(", ")))
}

fn lines(all: &ClientsSeen, floor: &AppFloor) -> Vec<String> {
    let mut found = vec![];
    for (platform, versions) in all {
        for (version, one) in versions {
            let build = one
                .last_build
                .map_or_else(String::new, |build| format!(" (build {build})"));
            let below = if floor.is_below(platform, version) {
                ", older than the floor"
            } else {
                ""
            };
            found.push(format!(
                "  App {platform} {version}{build}, last seen {}{below}",
                one.last_seen
            ));
        }
    }
    let seen = if found.is_empty() {
        found
    } else {
        [vec!["Apps seen:".to_owned()], found].concat()
    };
    floor_line(floor).into_iter().chain(seen).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_core::clients_seen::SeenVersion;
    use std::collections::BTreeMap;

    #[test]
    fn the_deprecated_handoffs_are_one_line_with_the_count_and_since_when_and_none_before_counting()
    {
        assert_eq!(deprecated_handoff_line(None), None);
        let counted = DeprecatedHandoffs {
            since: "2026-12-05T01:00:00Z".into(),
            count: 0,
        };
        assert_eq!(
            deprecated_handoff_line(Some(&counted)).as_deref(),
            Some("Deprecated app handoffs: 0 since 2026-12-05T01:00:00Z"),
            "none used is a count of 0, not a missing line"
        );
        let used = DeprecatedHandoffs {
            count: 7,
            ..counted
        };
        assert!(deprecated_handoff_line(Some(&used))
            .unwrap()
            .contains(": 7 since"));
    }

    #[test]
    fn what_was_seen_is_listed_by_platform_and_version_and_nothing_when_nothing_was() {
        assert!(lines(&ClientsSeen::new(), &AppFloor::default()).is_empty());
        let one = |build: Option<u64>| SeenVersion {
            last_seen: "2026-11-24T12:00:00Z".into(),
            last_build: build,
        };
        let all = BTreeMap::from([
            (
                "ios".to_owned(),
                BTreeMap::from([("0.3.0".to_owned(), one(Some(7)))]),
            ),
            (
                "macos".to_owned(),
                BTreeMap::from([("0.3.0".to_owned(), one(None))]),
            ),
        ]);
        assert_eq!(
            lines(&all, &AppFloor::default()),
            [
                "Apps seen:",
                "  App ios 0.3.0 (build 7), last seen 2026-11-24T12:00:00Z",
                "  App macos 0.3.0, last seen 2026-11-24T12:00:00Z",
            ]
        );
    }

    #[test]
    fn the_floor_is_said_and_each_release_older_than_it_is_marked() {
        let floor: AppFloor = serde_json::from_str(r#"{ "ios": "0.4.0" }"#).unwrap();
        let one = SeenVersion {
            last_seen: "2026-11-24T12:00:00Z".into(),
            last_build: None,
        };
        let all = BTreeMap::from([(
            "ios".to_owned(),
            BTreeMap::from([("0.3.9".to_owned(), one.clone()), ("0.4.0".to_owned(), one)]),
        )]);
        assert_eq!(
            lines(&all, &floor),
            [
                "Oldest app served (oldestApp): ios 0.4.0",
                "Apps seen:",
                "  App ios 0.3.9, last seen 2026-11-24T12:00:00Z, older than the floor",
                "  App ios 0.4.0, last seen 2026-11-24T12:00:00Z",
            ]
        );
        assert_eq!(
            lines(&ClientsSeen::new(), &floor),
            ["Oldest app served (oldestApp): ios 0.4.0"]
        );
    }

    #[test]
    fn the_floor_line_names_every_platform_that_has_one_in_a_fixed_order() {
        let floor: AppFloor =
            serde_json::from_str(r#"{ "linux": "0.2.0", "android": "1.0.2", "windows": "0.2.1", "macos": "0.4.1", "ios": "0.4.0" }"#)
                .unwrap();
        assert_eq!(
            lines(&ClientsSeen::new(), &floor),
            ["Oldest app served (oldestApp): ios 0.4.0, macos 0.4.1, android 1.0.2, windows 0.2.1, linux 0.2.0"]
        );
        let below = AppFloor::default();
        assert_eq!(floor_line(&below), None, "no floor, no line");
    }

    #[test]
    fn a_floor_that_does_not_read_is_said_with_what_is_wrong() {
        let floor: AppFloor = serde_json::from_str(r#"{ "ios": "0.4" }"#).unwrap();
        assert_eq!(
            lines(&ClientsSeen::new(), &floor),
            ["Oldest app served: none told to the apps, since oldestApp gives ios 0.4, which is not MAJOR.MINOR.PATCH"]
        );
    }
}
