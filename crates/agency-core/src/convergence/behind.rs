//! Since when a node that answered with an older version is behind (docs/protocol.md, "Convergence", `behindSince`): the
//! earliest time a version newer than its own is known to have been held, so that another change made meanwhile does not
//! make the time a later one.
use crate::error::Result;
use crate::node::Node;
use agency_proto::clock::{self, OffsetDateTime};
use agency_proto::org::SignedOrg;
use agency_proto::Timestamp;

/// A version, and when a node said it took it.
pub(super) type Taken<'a> = (u64, OffsetDateTime, &'a Timestamp);

/// When this node took the first version after `version` that it kept a note of: nothing for a node that holds what this
/// node holds, or a newer one.
pub(super) fn own_note_after(
    node: &Node,
    doc: &SignedOrg,
    version: u64,
) -> Result<Option<Timestamp>> {
    // Another node names `version`, so it can be any number: nothing is added to it.
    for newer in (version..=doc.body.version).skip(1) {
        let note = node.store().version_taken(&doc.body.org, newer)?;
        if let Some(at) = note.and_then(|at| Timestamp::parse(&at).ok()) {
            return Ok(Some(at));
        }
    }
    Ok(None)
}

/// The earliest of the home node's own note (`noted`) and of each time in `taken` for a version newer than `version`,
/// none of them ahead of `now`. The times of `taken` are not ahead of it already.
pub(super) fn behind_since(
    version: u64,
    noted: Option<&Timestamp>,
    taken: &[Taken<'_>],
    now: OffsetDateTime,
) -> Option<Timestamp> {
    let own = noted
        .and_then(|at| clock::parse(at.as_str()).map(|parsed| (parsed, at)))
        .filter(|(parsed, _)| *parsed <= now);
    taken
        .iter()
        .filter(|(newer, _, _)| *newer > version)
        .map(|(_, parsed, at)| (*parsed, *at))
        .chain(own)
        .min_by_key(|(parsed, _)| *parsed)
        .map(|(_, at)| at.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: &str = "2026-12-11T12:00:00Z";

    /// `behind_since` for a node that holds version 4, with the home node's note and what the nodes said they took.
    fn since(noted: Option<&str>, taken: &[(u64, &str)]) -> Option<String> {
        let stamp = |at: &str| Timestamp::parse(at).unwrap();
        let noted = noted.map(stamp);
        let stamps: Vec<(u64, Timestamp)> = taken.iter().map(|(v, at)| (*v, stamp(at))).collect();
        let taken: Vec<Taken<'_>> = stamps
            .iter()
            .map(|(version, at)| (*version, clock::parse(at.as_str()).unwrap(), at))
            .collect();
        behind_since(4, noted.as_ref(), &taken, clock::parse(NOW).unwrap())
            .map(|at| at.as_str().to_owned())
    }

    #[test]
    fn a_later_change_leaves_the_time_of_the_first_one_that_was_missed() {
        // The home node took version 5 at ten and holds version 6 since a quarter to twelve.
        assert_eq!(
            since(
                Some("2026-12-11T10:00:00Z"),
                &[(6, "2026-12-11T11:45:00Z"), (4, "2026-12-11T09:00:00Z")]
            )
            .as_deref(),
            Some("2026-12-11T10:00:00Z")
        );
    }

    #[test]
    fn a_node_that_took_a_newer_version_before_the_home_node_says_the_time() {
        assert_eq!(
            since(
                Some("2026-12-11T10:00:00Z"),
                &[(5, "2026-12-11T09:55:00Z"), (6, "2026-12-11T11:00:00Z")]
            )
            .as_deref(),
            Some("2026-12-11T09:55:00Z")
        );
    }

    #[test]
    fn a_node_that_holds_the_newest_known_is_behind_since_no_time() {
        assert_eq!(
            since(
                None,
                &[(4, "2026-12-11T09:00:00Z"), (3, "2026-12-11T08:00:00Z")]
            ),
            None
        );
    }

    #[test]
    fn a_note_ahead_of_the_clock_says_no_time() {
        assert_eq!(since(Some("2026-12-11T12:00:01Z"), &[]), None);
        assert_eq!(since(Some(NOW), &[]).as_deref(), Some(NOW));
    }
}
