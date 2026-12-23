//! The notices of a team's node that does not answer: one when none of the owner's reads of it has succeeded for 24
//! hours, and one when it answers again (docs/protocol.md, "Push notifications"). They are worked out from what the
//! replicas keep (`Replica::failing_since`) and from the notified list, so a restart of the node tells nothing twice and
//! a short outage tells nothing at all.
//!
//! A node is told of once for each org that has teams on it, however many teams wait on it. An outage is open from
//! the key `node/gone/<org>/<node>/<since>` (`since` is when the first read of the outage failed) until the key
//! `node/back/<org>/<node>/<since>` follows it.
use crate::error::Result;
use crate::node::Node;
use crate::notice::{Notice, NoticeKind};
use crate::push::Candidate;
use crate::views::{reads_teams, Replica};
use agency_proto::clock::{self, Duration};
use agency_proto::digest::sha256_hex;
use agency_proto::team_node_notice::{TeamNodeNotice, TeamNodeState};
use agency_proto::{Id, OrgDefinition, Timestamp};
use std::collections::BTreeMap;

/// How long a team node must not have answered before the owner is told.
pub const GONE_AFTER_HOURS: i64 = 24;

const GONE: &str = "node/gone/";
const BACK: &str = "node/back/";

/// A team that runs on another node: its id and label as the org's signed definition names them, and what this node
/// keeps of its reads. The label is never the one the team's node says in its view: that is the other node's text.
struct TeamOnNode {
    id: Id,
    label: String,
    replica: Replica,
}

/// The teams of one org that run on one other node.
struct Group {
    org: Id,
    /// What names the node in a key: a hash, so that no address is written to the notified list.
    node: String,
    teams: Vec<TeamOnNode>,
}

fn groups(node: &Node) -> Result<Vec<Group>> {
    let account = node.account();
    let mut found = vec![];
    for doc in node.store().read_orgs()? {
        let definition: &OrgDefinition = &doc.body;
        if definition.member(&account).is_none() || !reads_teams(definition, &account) {
            continue;
        }
        let mut by_node: BTreeMap<String, Vec<TeamOnNode>> = BTreeMap::new();
        for place in definition
            .teams()
            .filter(|place| !node.runs_here(&definition.org, &place.id))
        {
            let replica = node
                .store()
                .load_replica(&definition.org, &place.id)?
                .unwrap_or_default();
            by_node
                .entry(place.node.clone())
                .or_default()
                .push(TeamOnNode {
                    id: place.id.clone(),
                    label: place.label.clone(),
                    replica,
                });
        }
        for (origin, mut teams) in by_node {
            teams.sort_by(|a, b| a.id.cmp(&b.id));
            found.push(Group {
                org: definition.org.clone(),
                node: sha256_hex(origin.as_bytes())[..16].to_owned(),
                teams,
            });
        }
    }
    Ok(found)
}

/// A silence of one node that is told of, in the state it is in now.
struct Outage {
    org: Id,
    node: String,
    /// When its first read failed.
    since: String,
    is_back: bool,
    /// A read of one of its teams fails now. Beside `is_back` it is the start of what may become another silence.
    is_failing: bool,
    /// The first by id of the teams that wait on the node, its label in the org's definition, and how many wait.
    team: Id,
    label: String,
    teams: u32,
}

/// The silences of 24 hours that go on, and for each node that answers again the last one that was told. `notified` is
/// the list of what was told: it says which silence is open.
fn outages(node: &Node, notified: &[String]) -> Result<Vec<Outage>> {
    let now = node.now();
    let mut found = vec![];
    for group in groups(node)? {
        let prefix = format!("{GONE}{}/{}/", group.org, group.node);
        let told = notified
            .iter()
            .rev()
            .find_map(|key| key.strip_prefix(&prefix));
        let is_closed = told.is_some_and(|since| {
            let back = format!("{BACK}{}/{}/{since}", group.org, group.node);
            notified.contains(&back)
        });
        let failing: Vec<&TeamOnNode> = group
            .teams
            .iter()
            .filter(|team| team.replica.failing_since.is_some())
            .collect();
        let is_failing = !failing.is_empty();
        let (since, is_back) = match told {
            // The outage that was told is still going on.
            Some(since) if is_failing && !is_closed => (since, false),
            _ => match (silent_since(&failing, now), told) {
                (Some(since), _) => (since, false),
                // Answering: the end of an outage that was told, whether or not that was told too.
                (None, Some(since)) => (since, true),
                (None, None) => continue,
            },
        };
        let waiting: Vec<&TeamOnNode> = if is_back {
            group.teams.iter().collect()
        } else {
            failing
        };
        let Some(first) = waiting.first() else {
            continue;
        };
        found.push(Outage {
            org: group.org.clone(),
            node: group.node.clone(),
            since: since.to_owned(),
            is_back,
            is_failing,
            team: first.id.clone(),
            label: first.label.clone(),
            teams: u32::try_from(waiting.len()).unwrap_or(u32::MAX),
        });
    }
    Ok(found)
}

/// When the earliest of the failing reads was made, if that is `GONE_AFTER_HOURS` ago.
fn silent_since<'a>(failing: &[&'a TeamOnNode], now: clock::OffsetDateTime) -> Option<&'a str> {
    let (at, text) = failing
        .iter()
        .filter_map(|team| team.replica.failing_since.as_deref())
        .filter_map(|text| clock::parse(text).map(|at| (at, text)))
        .min_by_key(|(at, _)| *at)?;
    (now - at >= Duration::hours(GONE_AFTER_HOURS)).then_some(text)
}

/// The notices about the team nodes that do not answer, or answered again, by key. A notice stays a candidate for as
/// long as it is true, so that a destination that failed to take it is sent it again (`push_retries`); only a key not
/// yet told is sent.
pub(crate) fn team_node_candidates(
    node: &Node,
    is_hidden: bool,
    notified: &[String],
) -> Result<Vec<Candidate>> {
    let candidate = |outage: Outage| Candidate {
        key: format!(
            "{}{}/{}/{}",
            if outage.is_back { BACK } else { GONE },
            outage.org,
            outage.node,
            outage.since
        ),
        notice: Notice {
            kind: NoticeKind::TeamNode {
                org: outage.org,
                team: outage.team,
                label: (!is_hidden).then_some(outage.label),
                teams: outage.teams,
                is_back: outage.is_back,
            },
            badge: 0,
        },
    };
    Ok(outages(node, notified)?
        .into_iter()
        // "Answers again" is not sent late while a read of the node fails.
        .filter(|outage| !(outage.is_back && outage.is_failing))
        .map(candidate)
        .collect())
}

/// What the push kind `teamNode` tells of now, for the owner's client that reads it (`teamNodeNotices` of `/api/me`):
/// the same nodes, by the same bound and names. The end of an outage is given until the next one is told, also while a
/// read of the node fails for less than 24 hours, so that a client that reads now and then does not miss it.
pub fn team_node_notices(node: &Node) -> Result<Vec<TeamNodeNotice>> {
    let notified = node.store().notified()?.unwrap_or_default();
    let notice = |outage: Outage| {
        Some(TeamNodeNotice {
            since: Timestamp::parse(&outage.since).ok()?,
            org: outage.org,
            node: outage.node,
            state: if outage.is_back {
                TeamNodeState::Back
            } else {
                TeamNodeState::Gone
            },
            team: outage.team,
            label: outage.label,
            teams: outage.teams,
        })
    };
    Ok(outages(node, &notified)?
        .into_iter()
        .filter_map(notice)
        .collect())
}
