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
use agency_proto::{Id, OrgDefinition};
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

fn notice(group: &Group, teams: &[&TeamOnNode], is_hidden: bool, is_back: bool) -> Option<Notice> {
    let first = teams.first()?;
    // The label the org's definition gives the team, which its root signed, and never the one the team's node says.
    let label = (!is_hidden).then(|| first.label.clone());
    Some(Notice {
        kind: NoticeKind::TeamNode {
            org: group.org.clone(),
            team: first.id.clone(),
            label,
            teams: u32::try_from(teams.len()).unwrap_or(u32::MAX),
            is_back,
        },
        badge: 0,
    })
}

/// The notices about the team nodes that do not answer, or answered again, by key. `notified` is the list of what was
/// told: it says which outage is open. A notice stays a candidate for as long as it is true, so that a destination that
/// failed to take it is sent it again (`push_retries`); only a key not yet told is sent.
pub(crate) fn team_node_candidates(
    node: &Node,
    is_hidden: bool,
    notified: &[String],
) -> Result<Vec<Candidate>> {
    let now = node.now();
    let mut candidates = vec![];
    for group in groups(node)? {
        let prefix = format!("{GONE}{}/{}/", group.org, group.node);
        let own = |key: &&String| key.starts_with(&prefix);
        let latest_key = notified.iter().rev().find(own);
        let latest_since = latest_key.map(|key| key[prefix.len()..].to_owned());
        let is_closed = latest_since.as_ref().is_some_and(|since| {
            let back = format!("{BACK}{}/{}/{since}", group.org, group.node);
            notified.contains(&back)
        });
        let failing: Vec<&TeamOnNode> = group
            .teams
            .iter()
            .filter(|team| team.replica.failing_since.is_some())
            .collect();
        if failing.is_empty() {
            // Answering: the end of an outage that was told, whether or not that was told too.
            let Some(since) = latest_since else { continue };
            let all: Vec<&TeamOnNode> = group.teams.iter().collect();
            if let Some(notice) = notice(&group, &all, is_hidden, true) {
                candidates.push(Candidate {
                    key: format!("{BACK}{}/{}/{since}", group.org, group.node),
                    notice,
                });
            }
            continue;
        }
        let since = match latest_since {
            // The outage that was told is still going on.
            Some(since) if !is_closed => since,
            _ => {
                let earliest = failing
                    .iter()
                    .filter_map(|team| team.replica.failing_since.as_deref())
                    .filter_map(|text| clock::parse(text).map(|at| (at, text)))
                    .min_by_key(|(at, _)| *at);
                match earliest {
                    Some((at, text)) if now - at >= Duration::hours(GONE_AFTER_HOURS) => {
                        text.to_owned()
                    }
                    _ => continue,
                }
            }
        };
        if let Some(notice) = notice(&group, &failing, is_hidden, false) {
            candidates.push(Candidate {
                key: format!("{GONE}{}/{}/{since}", group.org, group.node),
                notice,
            });
        }
    }
    Ok(candidates)
}
