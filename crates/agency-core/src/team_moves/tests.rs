//! `moved_to` over generated version histories: a team moved away from this node when an earlier version placed it on one
//! of the node's own origins and the latest does not; a renamed own origin, a team never placed here, and a past that
//! cannot be shown are no move.
use super::moved_to;
use proptest::prelude::*;

const OWN: [&str; 2] = ["http://node-a.example", "http://node-b.example"];
const OTHER: [&str; 3] = [
    "http://far-x.example",
    "http://far-y.example",
    "https://far-z.example:8443",
];

fn is_own(origin: &str) -> bool {
    OWN.contains(&origin)
}

fn own() -> impl Strategy<Value = String> {
    (0..OWN.len()).prop_map(|at| OWN[at].to_owned())
}

fn other() -> impl Strategy<Value = String> {
    (0..OTHER.len()).prop_map(|at| OTHER[at].to_owned())
}

fn any_origin() -> impl Strategy<Value = String> {
    prop_oneof![own(), other()]
}

/// The places of the versions before the latest, newest first, each present as a kept version of the team.
fn newest_first(oldest_first: &[String]) -> Vec<Option<String>> {
    oldest_first.iter().rev().cloned().map(Some).collect()
}

proptest! {
    /// Placed here, then moved away: refused, whatever the team's places were before it came here and however many
    /// times it moved among other nodes afterwards, and the answer names the origin of the latest version.
    #[test]
    fn a_team_placed_here_and_then_moved_away_is_refused(
        before in proptest::collection::vec(any_origin(), 0..4),
        here in proptest::collection::vec(own(), 1..4),
        away in proptest::collection::vec(other(), 0..4),
        current in other(),
    ) {
        let history: Vec<String> = [before, here, away].concat();
        prop_assert_eq!(
            moved_to(&current, newest_first(&history), is_own),
            Some(current.as_str())
        );
    }

    /// The latest version names one of the node's own origins (it was renamed, or never left): served, whatever the
    /// versions before it say.
    #[test]
    fn a_team_placed_on_an_own_origin_now_is_served(
        history in proptest::collection::vec(any_origin(), 0..8),
        current in own(),
    ) {
        prop_assert_eq!(moved_to(&current, newest_first(&history), is_own), None);
    }

    /// Never placed on an own origin (a definition that lags behind the node's setup): served, however long the history.
    #[test]
    fn a_team_never_placed_here_is_served(
        history in proptest::collection::vec(other(), 0..8),
        current in other(),
    ) {
        prop_assert_eq!(moved_to(&current, newest_first(&history), is_own), None);
    }

    /// A version that is not kept here (or from before the team existed) ends the look: what lies behind it is not
    /// known, so nothing is refused for it.
    #[test]
    fn what_lies_behind_a_missing_version_is_not_looked_at(
        newer in proptest::collection::vec(other(), 0..4),
        older in proptest::collection::vec(any_origin(), 1..4),
        current in other(),
    ) {
        let mut earlier = newest_first(&newer);
        earlier.push(None);
        earlier.extend(newest_first(&older));
        prop_assert_eq!(moved_to(&current, earlier, is_own), None);
    }
}

#[test]
fn the_look_stops_where_the_answer_is_known() {
    // A latest version on an own origin never reads the versions before it.
    let earlier = std::iter::from_fn(|| panic!("a version before the latest was read"));
    assert_eq!(moved_to(OWN[0], earlier, is_own), None);
}
