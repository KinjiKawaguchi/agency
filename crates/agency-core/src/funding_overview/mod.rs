//! The owner's view of the funding of every node the account works on (`GET /api/funding`, docs/protocol.md, "Funding
//! read by another node"): this node's own sources, and each other node of the account's orgs as it answered this
//! node's signed read of its funding, or why it shows nothing. One refresh makes at most `MAX_READS` reads, and the
//! answer is kept for `KEPT_FOR`, so a screen that is refreshed does not send a burst of reads each time.
mod forecasts;
mod peer_words;
mod same_as;

pub use peer_words::{
    shown_release, Lenient, PeerFunding, PeerSource, MAX_LABEL_CHARS, MAX_RELEASE_CHARS,
    MAX_SOURCES,
};

use crate::client::home_nodes;
use crate::error::Result;
use crate::funding_read::funding_for;
use crate::node::Node;
use crate::peer_about::peer_origins;
use crate::peer_features::{support_of_peer, Support};
use crate::ports::PeerError;
use crate::read_auth::sign_for_peer;
use crate::routes;
use agency_proto::about::Capability;
use agency_proto::client::home_node_origin;
use agency_proto::clock::{Duration, OffsetDateTime};
use agency_proto::funding_overview::{
    FundingNode, FundingOverview, NodeFundingEntry, NodeFundingState,
};
use agency_proto::reason::ReasonCode;
use agency_proto::Id;
use forecasts::with_forecasts;
use peer_words::{shown_of_home, shown_of_peer, Shown};
use std::collections::BTreeMap;

/// The most reads one refresh makes of other nodes, counting each org a node is tried in.
pub const MAX_READS: usize = 16;
/// How long an answer is given again before the nodes are read again.
pub const KEPT_FOR: Duration = Duration::minutes(1);

/// Why a node shows nothing because the refresh had made its `MAX_READS` reads.
pub const CAP_REACHED: &str = "this node reached its cap of reads for one refresh";
/// Why a node shows nothing when it did not answer, or its answer could not be read.
pub const NO_ANSWER: &str = "the node gave no answer that could be read";
/// Why a node shows nothing when it answered with an error other than the stranger's.
pub const REFUSED: &str = "the node answered the read with an error";
/// Why a node is not asked when this node has not read lately what it offers.
pub const NOT_KNOWN: &str = "this node has not read lately what the node offers";

/// An answer given lately, and the configuration it was made with.
#[derive(Clone, Debug)]
pub struct KeptOverview {
    at: OffsetDateTime,
    config: String,
    overview: FundingOverview,
}

/// The funding of this node and of every other node of the account's orgs, for the node's owner (who may read it is
/// the route's rule). Given again for `KEPT_FOR` after it is made, unless the node's configuration changed.
pub async fn funding_overview(node: &Node) -> Result<FundingOverview> {
    let config = config_text(node);
    let now = node.now();
    if let Some(kept) = node.kept_funding_overview() {
        if kept.config == config && now - kept.at < KEPT_FOR {
            return Ok(with_forecasts(kept.overview, now));
        }
    }
    let overview = read_all(node).await?;
    node.keep_funding_overview(KeptOverview {
        at: now,
        config,
        overview: overview.clone(),
    });
    Ok(with_forecasts(overview, now))
}

/// The node's configuration as text, held beside a kept answer only to tell that it changed (in memory, never shown).
fn config_text(node: &Node) -> String {
    format!("{:?}", node.config())
}

/// What one node shows before `sameAs` is worked out.
enum Outcome {
    Sources(Vec<Shown>),
    Other(NodeFundingState),
}

async fn read_all(node: &Node) -> Result<FundingOverview> {
    let own = funding_for(node, &node.key().public()).sources;
    let mut outcomes = vec![(node.url(), Outcome::Sources(shown_of_home(own)))];
    outcomes.extend(read_peers(node).await?);
    let read: Vec<same_as::NodeSources> = outcomes
        .iter()
        .filter_map(|(origin, outcome)| match outcome {
            Outcome::Sources(shown) => Some((origin.clone(), shown.clone())),
            Outcome::Other(_) => None,
        })
        .collect();
    let mut filled = same_as::with_same_as(read)
        .into_iter()
        .map(|(_, cards)| cards);
    let config = node.config();
    let entries = outcomes
        .into_iter()
        .enumerate()
        .map(|(at, (origin, outcome))| {
            let state = match outcome {
                Outcome::Sources(_) => NodeFundingState::Read {
                    sources: filled.next().unwrap_or_default(),
                },
                Outcome::Other(state) => state,
            };
            NodeFundingEntry {
                node: FundingNode {
                    label: label_of(&config, &origin),
                    origin,
                },
                is_home: at == 0,
                state,
            }
        });
    Ok(FundingOverview {
        nodes: entries.collect(),
    })
}

/// The label of the node at `origin` from this node's records: the owner's label of it among their home nodes, or
/// else the origin's host. Nothing the node said of itself.
pub(crate) fn label_of(config: &crate::config::NodeConfig, origin: &str) -> String {
    let wanted = home_node_origin(origin);
    let listed = home_nodes(config).0;
    let named = listed
        .into_iter()
        .find(|one| wanted.is_some() && home_node_origin(&one.url) == wanted);
    match named {
        Some(one) => one.label,
        None => origin
            .split_once("://")
            .map_or(origin, |(_, host)| host)
            .to_owned(),
    }
}

/// The orgs a node shares with this node, each with the node's origin as that org's definition writes it.
type Spellings = BTreeMap<Id, String>;

/// The other nodes of the account's orgs, by their origin as the node writes it (`home_node_origin`), so that two
/// spellings of one node (the letter case of its host, a default port) are one node, read once.
fn peers(node: &Node) -> Result<BTreeMap<String, Spellings>> {
    let account = node.account();
    let mut shared: BTreeMap<String, Spellings> = BTreeMap::new();
    for doc in node.store().read_orgs()? {
        if doc.body.member(&account).is_none() {
            continue;
        }
        for origin in peer_origins(node, &doc.body) {
            let written = home_node_origin(&origin).unwrap_or_else(|| origin.clone());
            let orgs = shared.entry(written).or_default();
            orgs.insert(doc.body.org.clone(), origin);
        }
    }
    Ok(shared)
}

/// A node still to be read, and the shared orgs it has not been tried in yet, in id order, each with the node's origin
/// as that org writes it (what this node kept of the node in that org is kept under it).
struct ToRead {
    origin: String,
    orgs: Vec<(Id, String)>,
}

/// Reads each other node that offers its funding in the orgs it shares with this node, in id order, until one answer
/// is not the stranger's `404`. The nodes are read together, one try each a round; once `MAX_READS` reads are spent,
/// the nodes left show `CAP_REACHED`.
async fn read_peers(node: &Node) -> Result<Vec<(String, Outcome)>> {
    let mut done: BTreeMap<String, Outcome> = BTreeMap::new();
    let mut waiting = Vec::new();
    for (origin, orgs) in peers(node)? {
        match offered(node, &orgs) {
            Ok(()) => waiting.push(ToRead {
                origin,
                orgs: orgs.into_iter().collect(),
            }),
            Err(state) => {
                done.insert(origin, Outcome::Other(state));
            }
        }
    }
    let mut budget = MAX_READS;
    while !waiting.is_empty() {
        let past_cap = waiting.split_off(budget.min(waiting.len()));
        for left in past_cap {
            done.insert(
                left.origin,
                unreachable_for(CAP_REACHED, ReasonCode::NotAsked),
            );
        }
        budget -= waiting.len();
        let reads = waiting
            .iter()
            .map(|one| read_in(node, &one.orgs[0].0, &one.orgs[0].1));
        let answers = futures_util::future::join_all(reads).await;
        let mut next = Vec::new();
        for (mut one, answer) in waiting.into_iter().zip(answers) {
            match answer {
                Tried::Answered(outcome) => {
                    done.insert(one.origin, outcome);
                }
                Tried::NotFound if one.orgs.len() > 1 => {
                    one.orgs.remove(0);
                    next.push(one);
                }
                Tried::NotFound => {
                    done.insert(one.origin, Outcome::Other(NodeFundingState::NotShown));
                }
            }
        }
        waiting = next;
    }
    Ok(done.into_iter().collect())
}

/// Whether a node is asked: it lists `fundingReads` in what this node kept of it in any shared org. The state it shows
/// when it is not.
fn offered(node: &Node, orgs: &Spellings) -> Result<(), NodeFundingState> {
    let supports: Vec<Support> = orgs
        .iter()
        .map(|(org, origin)| support_of_peer(node, org, origin, Capability::FundingReads))
        .collect::<crate::error::Result<_>>()
        .map_err(|error| NodeFundingState::Unreachable {
            reason: error.message,
            code: Some(ReasonCode::NotAsked),
        })?;
    if supports.contains(&Support::Listed) {
        return Ok(());
    }
    let release = supports.into_iter().find_map(|support| match support {
        Support::Lacking { release } => Some(release),
        _ => None,
    });
    Err(match release {
        Some(release) => NodeFundingState::NotOffered {
            release: shown_release(&release),
        },
        None => NodeFundingState::Unreachable {
            reason: NOT_KNOWN.to_owned(),
            code: Some(ReasonCode::NotAsked),
        },
    })
}

fn unreachable_for(reason: &str, code: ReasonCode) -> Outcome {
    Outcome::Other(NodeFundingState::Unreachable {
        reason: reason.to_owned(),
        code: Some(code),
    })
}

/// What one read of a node in one org came to.
enum Tried {
    Answered(Outcome),
    /// The stranger's `404`: the node does not show its funding to this account in that org.
    NotFound,
}

async fn read_in(node: &Node, org: &Id, origin: &str) -> Tried {
    let path = routes::funding(org);
    let auth = match sign_for_peer(node, org, origin, &path) {
        Ok(auth) => auth,
        Err(error) => {
            return Tried::Answered(unreachable_for(&error.message, ReasonCode::NotAsked))
        }
    };
    match node.peers().get_funding(origin, &path, &auth).await {
        Ok(answer) => Tried::Answered(Outcome::Sources(shown_of_peer(answer))),
        Err(PeerError::Status { status: 404, .. }) => Tried::NotFound,
        Err(PeerError::Status { .. }) => {
            Tried::Answered(unreachable_for(REFUSED, ReasonCode::Refused))
        }
        Err(
            PeerError::Unreachable(_)
            | PeerError::Unread(_)
            | PeerError::NotConnected(_)
            | PeerError::Unopened(_),
        ) => Tried::Answered(unreachable_for(NO_ANSWER, ReasonCode::CouldNotReach)),
    }
}
