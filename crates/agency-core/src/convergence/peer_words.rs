//! What another node says of the version it holds, read as untrusted: each team is parsed on its own, so that one this
//! node cannot read hides only itself, and only teams of the org's definition as this node holds it are shown.
use crate::funding_overview::Lenient;
use agency_proto::convergence::{TeamConvergence, TeamConvergenceState};
use agency_proto::org::OrgDefinition;
use agency_proto::Timestamp;
use serde::Deserialize;

/// At most this many teams are taken from one node's answer; the rest are not shown.
pub const MAX_TEAMS: usize = 200;

/// A node's answer to `GET /fed/v1/orgs/<org>/convergence` as it is parsed here: `NodeConvergence`, with `tookAt` and
/// each team parsed on their own, so that one this node cannot read is skipped.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerConvergence {
    pub version: u64,
    #[serde(default)]
    pub took_at: Option<Lenient<Timestamp>>,
    #[serde(default)]
    pub teams: Vec<Lenient<TeamConvergence>>,
}

/// What may be shown of a peer's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Shown {
    pub version: u64,
    pub took_at: Option<Timestamp>,
    pub teams: Vec<TeamConvergence>,
}

/// The parts of a peer's answer that may be shown: `tookAt` when it is a UTC time, and of its first `MAX_TEAMS` teams
/// those this node can read, whose state it knows, that the definition lists, each once (the first).
pub(super) fn shown_of_peer(answer: PeerConvergence, definition: &OrgDefinition) -> Shown {
    let took_at = answer.took_at.and_then(Lenient::known);
    let mut teams: Vec<TeamConvergence> = Vec::new();
    let readable = answer
        .teams
        .into_iter()
        .take(MAX_TEAMS)
        .filter_map(Lenient::known);
    for team in readable {
        let is_known = team.state != TeamConvergenceState::Unknown;
        let is_listed = definition.team(&team.team).is_some();
        let is_new = teams.iter().all(|one| one.team != team.team);
        if is_known && is_listed && is_new {
            teams.push(team);
        }
    }
    Shown {
        version: answer.version,
        took_at,
        teams,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn definition() -> OrgDefinition {
        use agency_proto::org::{Root, TeamPlace};
        use agency_proto::{AccountKey, Id};
        let id = |raw: &str| Id::parse(raw).unwrap();
        let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
        let at = "2026-11-24T12:00:00Z".to_owned();
        OrgDefinition::new(id("acme"), "Acme".into(), root, at).with_teams(vec![
            TeamPlace::new(id("app"), "App", "https://lab.example"),
            TeamPlace::new(id("web"), "Web", "https://lab.example"),
        ])
    }

    fn read(answer: serde_json::Value) -> Shown {
        shown_of_peer(serde_json::from_value(answer).unwrap(), &definition())
    }

    #[test]
    fn a_team_this_node_cannot_read_hides_only_itself() {
        let shown = read(json!({
            "version": 3, "tookAt": "2026-12-11T10:00:00Z",
            "teams": [
                { "team": "app", "state": "refused" },
                { "team": "Not An Id", "state": "running" },
                { "team": "elsewhere", "state": "running" },
                { "team": "web", "state": "notStarted" },
                { "team": "web", "state": "running" },
                7
            ]
        }));
        assert_eq!(shown.version, 3);
        assert_eq!(
            shown.took_at.as_ref().map(Timestamp::as_str),
            Some("2026-12-11T10:00:00Z")
        );
        assert_eq!(
            shown.teams,
            vec![TeamConvergence {
                team: agency_proto::Id::parse("web").unwrap(),
                state: TeamConvergenceState::NotStarted,
            }]
        );
    }

    #[test]
    fn a_time_that_is_not_utc_is_left_out() {
        for took_at in [
            json!("yesterday"),
            json!("2026-12-11T10:00:00+09:00"),
            json!(5),
        ] {
            let shown = read(json!({ "version": 1, "tookAt": took_at, "teams": [] }));
            assert_eq!(shown.took_at, None, "{took_at}");
        }
    }

    #[test]
    fn at_most_the_first_teams_are_taken() {
        let teams: Vec<_> = (0..=MAX_TEAMS)
            .map(|_| json!({ "team": "zzz", "state": "running" }))
            .chain([json!({ "team": "app", "state": "running" })])
            .collect();
        let shown = read(json!({ "version": 1, "teams": teams }));
        assert!(shown.teams.is_empty());
    }

    /// One team of a peer's answer, from a small set of ids (listed, not listed, not an id) and states (known, a newer
    /// node's, not a state), or a value that is no team at all.
    fn any_team() -> impl proptest::strategy::Strategy<Value = serde_json::Value> {
        use proptest::prelude::*;
        let ids = prop::sample::select(vec!["app", "web", "elsewhere", "Not An Id", ""]);
        let states = prop::sample::select(vec![
            "running",
            "notStarted",
            "notConfigured",
            "refused",
            "unknown",
        ]);
        let applied = proptest::option::of(0u64..10);
        prop_oneof![
            9 => (ids, states, applied).prop_map(|(team, state, applied)| match applied {
                Some(applied) => json!({ "team": team, "state": state, "applied": applied }),
                None => json!({ "team": team, "state": state }),
            }),
            1 => Just(json!(7)),
        ]
    }

    proptest::proptest! {
        /// Whatever a peer answers, what is shown are teams of the definition, each once, in a state this node knows,
        /// in the order the peer gave them, and no more than `MAX_TEAMS` of them.
        #[test]
        fn only_teams_of_the_definition_are_shown_each_once_in_a_known_state(
            teams in proptest::collection::vec(any_team(), 0..=MAX_TEAMS + 20)
        ) {
            let given = teams.clone();
            let shown = read(json!({ "version": 1, "teams": teams }));
            let definition = definition();
            let mut seen = std::collections::BTreeSet::new();
            for team in &shown.teams {
                proptest::prop_assert!(definition.team(&team.team).is_some());
                proptest::prop_assert!(team.state != TeamConvergenceState::Unknown);
                proptest::prop_assert!(seen.insert(team.team.clone()), "{} twice", team.team);
            }
            proptest::prop_assert!(shown.teams.len() <= MAX_TEAMS);
            // Of the first `MAX_TEAMS` entries, the first one of each listed team that is readable and in a known state.
            let firsts = given
                .into_iter()
                .take(MAX_TEAMS)
                .filter_map(|raw| serde_json::from_value::<TeamConvergence>(raw).ok())
                .filter(|team| team.state != TeamConvergenceState::Unknown)
                .filter(|team| definition.team(&team.team).is_some())
                .fold(Vec::new(), |mut kept: Vec<TeamConvergence>, team| {
                    if kept.iter().all(|one| one.team != team.team) {
                        kept.push(team);
                    }
                    kept
                });
            proptest::prop_assert_eq!(shown.teams, firsts);
        }
    }
}
