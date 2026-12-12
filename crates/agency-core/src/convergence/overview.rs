//! The owner's view of which version each node of an org holds (`GET /api/orgs/<org>/convergence`): this node's own,
//! and each other node of the org as it answered this node's signed read, or why it shows nothing. One refresh makes at
//! most `MAX_READS` reads, and the answer is kept for `KEPT_FOR`, so a screen that is refreshed does not send a burst of
//! reads each time.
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
/// `KEPT_FOR` after it is made, unless this node took another version since; `isLate` is worked out at each answer.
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
    let nodes: Vec<NodeConvergenceEntry> = std::iter::once(home)
        .chain(
            peers
                .into_iter()
                .map(|(origin, state)| entry(origin, false, state)),
        )
        .collect();
    Ok(OrgConvergence {
        org: doc.body.org.clone(),
        newest: newest_of(&nodes),
        nodes,
    })
}

fn read_state(own: NodeConvergence) -> NodeConvergenceState {
    NodeConvergenceState::Read {
        version: own.version,
        took_at: own.took_at,
        is_late: false,
        teams: own.teams,
    }
}

/// The newest version any node that answered holds, and the earliest time one of them said it took it.
fn newest_of(nodes: &[NodeConvergenceEntry]) -> NewestVersion {
    let read: Vec<(u64, Option<&Timestamp>)> = nodes
        .iter()
        .filter_map(|one| match &one.state {
            NodeConvergenceState::Read {
                version, took_at, ..
            } => Some((*version, took_at.as_ref())),
            _ => None,
        })
        .collect();
    let version = read.iter().map(|(version, _)| *version).max().unwrap_or(0);
    let since = read
        .iter()
        .filter(|(held, _)| *held == version)
        .filter_map(|(_, at)| {
            let at = *at;
            at.and_then(|at| agency_proto::clock::parse(at.as_str()).map(|parsed| (parsed, at)))
        })
        .min_by_key(|(parsed, _)| *parsed)
        .map(|(_, at)| at.clone());
    NewestVersion { version, since }
}

/// `convergence` with each node that answered marked late or not at `now`.
fn with_lateness(convergence: OrgConvergence, now: OffsetDateTime) -> OrgConvergence {
    let newest = convergence.newest.clone();
    let nodes = convergence
        .nodes
        .into_iter()
        .map(|entry| {
            let state = match entry.state {
                NodeConvergenceState::Read {
                    version,
                    took_at,
                    teams,
                    ..
                } => NodeConvergenceState::Read {
                    version,
                    took_at,
                    is_late: is_late(version, &newest, now),
                    teams,
                },
                other => other,
            };
            NodeConvergenceEntry { state, ..entry }
        })
        .collect();
    OrgConvergence {
        nodes,
        ..convergence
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
    fn a_node_behind_is_late_only_past_the_wait() {
        let convergence = OrgConvergence {
            org: Id::parse("acme").unwrap(),
            newest: NewestVersion {
                version: 5,
                since: Some(Timestamp::parse("2026-12-11T10:00:00Z").unwrap()),
            },
            nodes: vec![read(4, None), read(5, None)],
        };
        let late = |at: &str| -> Vec<bool> {
            let now = agency_proto::clock::parse(at).unwrap();
            with_lateness(convergence.clone(), now)
                .nodes
                .into_iter()
                .map(|one| matches!(one.state, NodeConvergenceState::Read { is_late: true, .. }))
                .collect()
        };
        assert_eq!(late("2026-12-11T10:09:59Z"), [false, false]);
        assert_eq!(late("2026-12-11T10:10:01Z"), [true, false]);
    }
}
