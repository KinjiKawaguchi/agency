//! The owner's view of which version each node of an org holds (`GET /api/orgs/<org>/convergence`): this node's own,
//! and each other node of the org as it answered this node's signed read, or why it shows nothing. One refresh makes at
//! most `MAX_READS` reads, and the answer is kept for `KEPT_FOR`, so a screen that is refreshed does not send a burst of
//! reads each time.
use super::behind::{behind_since, own_note_after, Taken};
use super::own_convergence;
use super::peer_words::{shown_of_peer, Shown};
use crate::error::{Error, Result};
use crate::funding_overview::{label_of, shown_release};
use crate::node::Node;
use crate::peer_about::peer_origins;
use crate::peer_features::{support_of_peer, Support};
use crate::ports::PeerError;
use crate::read_auth::sign_for_peer;
use crate::routes;
use agency_proto::about::Capability;
use agency_proto::client::home_node_origin;
use agency_proto::clock::{Duration, OffsetDateTime};
use agency_proto::convergence::{
    is_late, ConvergenceNode, NewestVersion, NodeConvergence, NodeConvergenceEntry,
    NodeConvergenceState, OrgConvergence,
};
use agency_proto::org::SignedOrg;
use agency_proto::reason::ReasonCode;
use agency_proto::{Id, Timestamp};
use std::collections::BTreeMap;

/// The most nodes one refresh reads.
pub const MAX_READS: usize = 16;
/// How long an answer is given again before the nodes are read again.
pub const KEPT_FOR: Duration = Duration::seconds(15);

/// Why a node shows nothing because the refresh had made its `MAX_READS` reads.
pub const CAP_REACHED: &str = "this node reached its cap of reads for one refresh";
/// Why a node shows nothing when it did not answer, or its answer could not be read.
pub const NO_ANSWER: &str = "the node gave no answer that could be read";
/// Why a node shows nothing when it answered that it has no such route.
pub const NOT_SERVED: &str = "the node does not answer which version it holds";
/// Why a node shows nothing when it answered with an error.
pub const REFUSED: &str = "the node answered the read with an error";
/// Why a node is not asked when this node has not read lately what it offers.
pub const NOT_KNOWN: &str = "this node has not read lately what the node offers";

/// An answer given lately, and when and from which version of the definition it was made.
#[derive(Clone, Debug)]
pub struct KeptConvergence {
    at: OffsetDateTime,
    version: u64,
    convergence: OrgConvergence,
}

/// Which version each node of `org` holds, for the node's owner (who may read it is the route's rule). Given again for
/// `KEPT_FOR` after it is made, unless this node took another version since; `isLate` and `behindSince` are worked out
/// at each answer.
pub async fn org_convergence(node: &Node, org: &Id) -> Result<OrgConvergence> {
    let doc = node
        .store()
        .load_org(org)?
        .ok_or_else(|| Error::not_found(format!("this node does not hold org {org}")))?;
    let now = node.now();
    let kept = node
        .kept_convergence(org)
        .filter(|kept| kept.version == doc.body.version && now - kept.at < KEPT_FOR);
    let convergence = match kept {
        Some(kept) => kept.convergence,
        None => {
            let made = read_all(node, &doc).await?;
            node.keep_convergence(
                org,
                KeptConvergence {
                    at: now,
                    version: doc.body.version,
                    convergence: made.clone(),
                },
            );
            made
        }
    };
    Ok(with_lateness(convergence, now))
}

async fn read_all(node: &Node, doc: &SignedOrg) -> Result<OrgConvergence> {
    let own = own_convergence(node, doc).await?;
    let config = node.config();
    let entry = |origin: String, is_home: bool, state: NodeConvergenceState| NodeConvergenceEntry {
        node: ConvergenceNode {
            label: label_of(&config, &origin),
            origin,
        },
        is_home,
        state,
    };
    let home = entry(node.url(), true, read_state(own));
    let peers = read_peers(node, doc).await;
    let nodes = std::iter::once(home)
        .chain(
            peers
                .into_iter()
                .map(|(origin, state)| entry(origin, false, state)),
        )
        .map(|one| with_own_note(node, doc, one))
        .collect::<Result<Vec<_>>>()?;
    Ok(OrgConvergence {
        org: doc.body.org.clone(),
        newest: newest_of(&nodes),
        nodes,
    })
}

/// `entry` with `behind_since` as this node's own notes say it: what an answer settles with the other nodes' words and
/// its clock (`with_lateness`).
fn with_own_note(
    node: &Node,
    doc: &SignedOrg,
    entry: NodeConvergenceEntry,
) -> Result<NodeConvergenceEntry> {
    let state = match entry.state {
        NodeConvergenceState::Read {
            version,
            took_at,
            is_late,
            teams,
            ..
        } => NodeConvergenceState::Read {
            behind_since: own_note_after(node, doc, version)?,
            version,
            took_at,
            is_late,
            teams,
        },
        other => other,
    };
    Ok(NodeConvergenceEntry { state, ..entry })
}

fn read_state(own: NodeConvergence) -> NodeConvergenceState {
    NodeConvergenceState::Read {
        version: own.version,
        took_at: own.took_at,
        is_late: false,
        behind_since: None,
        teams: own.teams,
    }
}

/// The newest version of the nodes that answered (`newest_settled`), before it is settled at the clock of an answer.
fn newest_of(nodes: &[NodeConvergenceEntry]) -> NewestVersion {
    newest_settled(nodes, None)
}

/// The newest version of the nodes that answered: the home node's own, or one a node said when it took, at a time not
/// ahead of `now` (any time when there is no `now`); `since` the earliest such time among the nodes that hold it. A
/// version a node names without such a time moves nothing: no time says how long it has been held.
fn newest_settled(nodes: &[NodeConvergenceEntry], now: Option<OffsetDateTime>) -> NewestVersion {
    let taken = taken_by(nodes, now);
    let home = nodes.iter().find_map(|one| match &one.state {
        NodeConvergenceState::Read { version, .. } if one.is_home => Some(*version),
        _ => None,
    });
    let version = taken
        .iter()
        .map(|(version, _, _)| *version)
        .chain(home)
        .max()
        .unwrap_or(0);
    let since = taken
        .iter()
        .filter(|(held, _, _)| *held == version)
        .min_by_key(|(_, parsed, _)| *parsed)
        .map(|(_, _, at)| (*at).clone());
    NewestVersion { version, since }
}

/// Each version a node that answered said it took, with that time, parsed, when it is not ahead of `now`.
fn taken_by(nodes: &[NodeConvergenceEntry], now: Option<OffsetDateTime>) -> Vec<Taken<'_>> {
    nodes
        .iter()
        .filter_map(|one| match &one.state {
            NodeConvergenceState::Read {
                version,
                took_at: Some(at),
                ..
            } => agency_proto::clock::parse(at.as_str()).map(|parsed| (*version, parsed, at)),
            _ => None,
        })
        .filter(|(_, parsed, _)| now.is_none_or(|now| *parsed <= now))
        .collect()
}

/// Whether a node that holds `version` is late at `now`: some node said it took a newer version more than
/// `LATE_AFTER_SECONDS` before `now`, at a time not ahead of it. Another node's word can make a node late, never
/// make it not late.
fn is_behind(version: u64, taken: &[Taken<'_>], now: OffsetDateTime) -> bool {
    taken.iter().any(|(newer, _, at)| {
        let newest = NewestVersion {
            version: *newer,
            since: Some((*at).clone()),
        };
        is_late(version, &newest, now)
    })
}

/// `convergence` settled at `now`: its `newest` worked out again, and each node that answered marked late or not, with
/// since when it is behind.
fn with_lateness(convergence: OrgConvergence, now: OffsetDateTime) -> OrgConvergence {
    let newest = newest_settled(&convergence.nodes, Some(now));
    let taken = taken_by(&convergence.nodes, Some(now));
    let settled: Vec<(bool, Option<Timestamp>)> = convergence
        .nodes
        .iter()
        .map(|entry| match &entry.state {
            NodeConvergenceState::Read {
                version,
                behind_since: noted,
                ..
            } => (
                is_behind(*version, &taken, now),
                behind_since(*version, noted.as_ref(), &taken, now),
            ),
            _ => (false, None),
        })
        .collect();
    let nodes = convergence
        .nodes
        .into_iter()
        .zip(settled)
        .map(|(entry, (is_late, behind_since))| {
            let state = match entry.state {
                NodeConvergenceState::Read {
                    version,
                    took_at,
                    teams,
                    ..
                } => NodeConvergenceState::Read {
                    version,
                    took_at,
                    is_late,
                    behind_since,
                    teams,
                },
                other => other,
            };
            NodeConvergenceEntry { state, ..entry }
        })
        .collect();
    OrgConvergence {
        org: convergence.org,
        newest,
        nodes,
    }
}

/// The other nodes of the org, by their origin as the node writes it (`home_node_origin`), so that two spellings of
/// one node are one node, read once; each with the origin as the definition writes it.
fn peers(node: &Node, doc: &SignedOrg) -> BTreeMap<String, String> {
    let mut shared = BTreeMap::new();
    for origin in peer_origins(node, &doc.body) {
        let written = home_node_origin(&origin).unwrap_or_else(|| origin.clone());
        shared.entry(written).or_insert(origin);
    }
    shared
}

/// Reads each other node of the org that lists `convergence`, all together; past `MAX_READS`, the nodes left show
/// `CAP_REACHED`.
async fn read_peers(node: &Node, doc: &SignedOrg) -> Vec<(String, NodeConvergenceState)> {
    let org = &doc.body.org;
    let mut done: BTreeMap<String, NodeConvergenceState> = BTreeMap::new();
    let mut waiting = Vec::new();
    for (origin, spelled) in peers(node, doc) {
        match offered(node, org, &spelled) {
            Ok(()) if waiting.len() < MAX_READS => waiting.push((origin, spelled)),
            Ok(()) => {
                done.insert(origin, unreachable(CAP_REACHED, ReasonCode::NotAsked));
            }
            Err(state) => {
                done.insert(origin, state);
            }
        }
    }
    let reads = waiting
        .iter()
        .map(|(_, spelled)| read_one(node, doc, spelled));
    let answers = futures_util::future::join_all(reads).await;
    for ((origin, _), state) in waiting.into_iter().zip(answers) {
        done.insert(origin, state);
    }
    done.into_iter().collect()
}

/// Whether a node is asked: it lists `convergence` in what this node kept of it. The state it shows when it is not.
fn offered(node: &Node, org: &Id, origin: &str) -> Result<(), NodeConvergenceState> {
    let support = support_of_peer(node, org, origin, Capability::Convergence).map_err(|error| {
        NodeConvergenceState::Unreachable {
            reason: error.message,
            code: ReasonCode::NotAsked,
        }
    })?;
    match support {
        Support::Listed => Ok(()),
        Support::Lacking { release } => Err(NodeConvergenceState::NotOffered {
            release: shown_release(&release),
        }),
        Support::Unknown => Err(unreachable(NOT_KNOWN, ReasonCode::NotAsked)),
    }
}

fn unreachable(reason: &str, code: ReasonCode) -> NodeConvergenceState {
    NodeConvergenceState::Unreachable {
        reason: reason.to_owned(),
        code,
    }
}

async fn read_one(node: &Node, doc: &SignedOrg, origin: &str) -> NodeConvergenceState {
    let path = routes::convergence(&doc.body.org);
    let auth = match sign_for_peer(node, &doc.body.org, origin, &path) {
        Ok(auth) => auth,
        Err(error) => {
            return NodeConvergenceState::Unreachable {
                reason: error.message,
                code: ReasonCode::NotAsked,
            }
        }
    };
    match node.peers().get_convergence(origin, &path, &auth).await {
        Ok(answer) => {
            let Shown {
                version,
                took_at,
                teams,
            } = shown_of_peer(answer, &doc.body);
            NodeConvergenceState::Read {
                version,
                took_at,
                is_late: false,
                behind_since: None,
                teams,
            }
        }
        Err(PeerError::Status { status: 404, .. }) => {
            unreachable(NOT_SERVED, ReasonCode::NotServed)
        }
        Err(PeerError::Status { .. }) => unreachable(REFUSED, ReasonCode::Refused),
        Err(PeerError::Unreachable(_)) => unreachable(NO_ANSWER, ReasonCode::CouldNotReach),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(state: NodeConvergenceState) -> NodeConvergenceEntry {
        NodeConvergenceEntry {
            node: ConvergenceNode {
                origin: "https://lab.example".into(),
                label: "lab".into(),
            },
            is_home: false,
            state,
        }
    }

    fn read(version: u64, took_at: Option<&str>) -> NodeConvergenceEntry {
        entry(NodeConvergenceState::Read {
            version,
            took_at: took_at.map(|at| Timestamp::parse(at).unwrap()),
            is_late: false,
            behind_since: None,
            teams: vec![],
        })
    }

    #[test]
    fn the_newest_is_since_the_first_node_that_took_it() {
        let nodes = [
            read(4, Some("2026-12-11T09:00:00Z")),
            read(5, Some("2026-12-11T10:05:00Z")),
            read(5, None),
            read(5, Some("2026-12-11T10:00:00Z")),
            entry(unreachable(NO_ANSWER, ReasonCode::CouldNotReach)),
        ];
        let newest = newest_of(&nodes);
        assert_eq!(newest.version, 5);
        assert_eq!(
            newest.since.as_ref().map(Timestamp::as_str),
            Some("2026-12-11T10:00:00Z")
        );
    }

    #[test]
    fn only_the_home_nodes_version_counts_without_a_time_wherever_it_is_listed() {
        let home = NodeConvergenceEntry {
            is_home: true,
            ..read(5, None)
        };
        let newest = newest_of(&[read(99, None), home]);
        assert_eq!(
            newest.version, 5,
            "another node's version named without a time moves nothing"
        );
    }

    /// Which nodes are late at `now`.
    fn late_at(nodes: Vec<NodeConvergenceEntry>, now: &str) -> Vec<bool> {
        let convergence = OrgConvergence {
            org: Id::parse("acme").unwrap(),
            newest: newest_of(&nodes),
            nodes,
        };
        with_lateness(convergence, agency_proto::clock::parse(now).unwrap())
            .nodes
            .into_iter()
            .map(|one| matches!(one.state, NodeConvergenceState::Read { is_late: true, .. }))
            .collect()
    }

    #[test]
    fn a_version_named_without_a_time_or_ahead_of_the_clock_leaves_the_others_as_they_are() {
        for named in [
            read(99, None),
            read(6, Some("2099-01-01T00:00:00Z")),
            read(7, Some("2026-12-11T11:59:00Z")),
        ] {
            let nodes = vec![
                read(5, Some("2026-12-11T10:00:00Z")),
                read(4, Some("2026-12-11T09:00:00Z")),
                named,
            ];
            let late = late_at(nodes, "2026-12-11T12:00:00Z");
            assert!(late[1], "{late:?}");
        }
    }

    #[test]
    fn the_newest_is_settled_at_the_clock_of_the_answer() {
        let home = NodeConvergenceEntry {
            is_home: true,
            ..read(5, None)
        };
        let nodes = vec![
            home,
            read(4, Some("2026-12-11T09:00:00Z")),
            read(6, Some("2026-12-11T12:30:00Z")),
            read(99, None),
        ];
        let convergence = OrgConvergence {
            org: Id::parse("acme").unwrap(),
            newest: newest_of(&nodes),
            nodes,
        };
        let at = |now: &str| {
            with_lateness(
                convergence.clone(),
                agency_proto::clock::parse(now).unwrap(),
            )
            .newest
        };
        assert_eq!(
            at("2026-12-11T12:00:00Z"),
            NewestVersion {
                version: 5,
                since: None
            }
        );
        assert_eq!(
            at("2026-12-11T12:30:00Z"),
            NewestVersion {
                version: 6,
                since: Some(Timestamp::parse("2026-12-11T12:30:00Z").unwrap()),
            }
        );
    }

    fn any_read() -> impl proptest::strategy::Strategy<Value = NodeConvergenceEntry> {
        use proptest::prelude::*;
        (1u64..8, proptest::option::of(0i64..240)).prop_map(|(version, minutes)| {
            let at = minutes.map(|minutes| {
                let at = agency_proto::clock::parse("2026-12-11T10:00:00Z").unwrap()
                    + Duration::minutes(minutes);
                agency_proto::clock::format(at)
            });
            read(version, at.as_deref())
        })
    }

    proptest::proptest! {
        /// For every set of nodes and every node added to it, whatever version and time it names: a node that was late
        /// is late still. What one node says can make another late, never make it not late.
        #[test]
        fn what_another_node_says_never_makes_a_late_node_not_late(
            nodes in proptest::collection::vec(any_read(), 1..6),
            named in any_read(),
            now in 0i64..240,
        ) {
            let now = agency_proto::clock::format(
                agency_proto::clock::parse("2026-12-11T10:00:00Z").unwrap() + Duration::minutes(now),
            );
            let before = late_at(nodes.clone(), &now);
            let after = late_at(nodes.into_iter().chain(std::iter::once(named)).collect(), &now);
            for (was, is) in before.iter().zip(&after) {
                proptest::prop_assert!(!was || *is, "{before:?} {after:?}");
            }
        }
    }

    /// Since when each node is behind at `now`, and whether it is late.
    fn settled_at(
        nodes: Vec<NodeConvergenceEntry>,
        now: OffsetDateTime,
    ) -> Vec<(Option<OffsetDateTime>, bool)> {
        let convergence = OrgConvergence {
            org: Id::parse("acme").unwrap(),
            newest: newest_of(&nodes),
            nodes,
        };
        let since = |at: &Timestamp| agency_proto::clock::parse(at.as_str()).unwrap();
        with_lateness(convergence, now)
            .nodes
            .into_iter()
            .map(|one| match one.state {
                NodeConvergenceState::Read {
                    is_late,
                    behind_since,
                    ..
                } => (behind_since.as_ref().map(since), is_late),
                _ => (None, false),
            })
            .collect()
    }

    /// A node that answered, with the home node's own note of the first version after its own.
    fn any_noted_read() -> impl proptest::strategy::Strategy<Value = NodeConvergenceEntry> {
        use proptest::prelude::*;
        (any_read(), proptest::option::of(0i64..240)).prop_map(|(mut entry, minutes)| {
            if let NodeConvergenceState::Read { behind_since, .. } = &mut entry.state {
                *behind_since = minutes.map(|minutes| {
                    let at = agency_proto::clock::parse("2026-12-11T10:00:00Z").unwrap()
                        + Duration::minutes(minutes);
                    Timestamp::parse(&agency_proto::clock::format(at)).unwrap()
                });
            }
            entry
        })
    }

    proptest::proptest! {
        /// For every set of nodes and every node added to it: a late node says since when it is behind, more than the
        /// wait ago; no time is ahead of the clock; and what another node says makes no time a later one, nor takes it
        /// away.
        #[test]
        fn a_late_node_says_since_when_and_no_other_node_makes_it_later(
            nodes in proptest::collection::vec(any_noted_read(), 1..6),
            named in any_noted_read(),
            now in 0i64..240,
        ) {
            let now = agency_proto::clock::parse("2026-12-11T10:00:00Z").unwrap() + Duration::minutes(now);
            let before = settled_at(nodes.clone(), now);
            let after = settled_at(nodes.into_iter().chain(std::iter::once(named)).collect(), now);
            let wait = Duration::seconds(agency_proto::convergence::LATE_AFTER_SECONDS);
            for (since, is_late) in &before {
                proptest::prop_assert!(since.is_none_or(|since| since <= now));
                proptest::prop_assert!(!is_late || since.is_some_and(|since| now - since > wait));
            }
            for ((was, _), (is, _)) in before.iter().zip(&after) {
                proptest::prop_assert!(was.is_none_or(|was| is.is_some_and(|is| is <= was)));
            }
        }
    }

    #[test]
    fn a_node_behind_is_late_only_past_the_wait() {
        let late = |at: &str| {
            let nodes = vec![
                read(4, Some("2026-12-11T09:00:00Z")),
                read(5, Some("2026-12-11T10:00:00Z")),
            ];
            late_at(nodes, at)
        };
        assert_eq!(late("2026-12-11T10:09:59Z"), [false, false]);
        assert_eq!(late("2026-12-11T10:10:01Z"), [true, false]);
    }
}
