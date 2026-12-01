//! The root's node gathers the org's copy of the agent messages (agency#1373): the copy of each team, from this node
//! for its own teams and by a signed read of the root's account from the node of each other team. It is the owner's
//! read, and the lead's through its tools; nothing here tells a session of it.
use super::{copies_of, CopiedMessage, TeamCopies};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs::is_root;
use crate::ports::PeerError;
use crate::read_auth::sign_team_read;
use crate::routes;
use agency_proto::org::TeamPlace;
use agency_proto::Id;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The most agent messages one read of the org's copy gives, and how many it gives when the caller does not say.
pub const ORG_COPIES_MOST: usize = 1000;
pub const ORG_COPIES_DEFAULT: usize = 100;

/// The org's agent messages, the newest first cut to the limit and then given oldest first, and what was read of each
/// team.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrgCopies {
    pub messages: Vec<CopiedMessage>,
    pub teams: Vec<TeamRead>,
}

/// What was read of one team: how many of its copies its node's cap dropped in the last 7 days, or why it was not read
/// (its node did not answer, or has no copy to give), in this node's words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamRead {
    pub team: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dropped_early: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unread: Option<String>,
}

/// The org's copy, read on the root's node, at most `limit` messages (1 to 1000).
pub async fn org_copies(node: &Node, org: &Id, limit: usize) -> Result<OrgCopies> {
    if !(1..=ORG_COPIES_MOST).contains(&limit) {
        return Err(Error::bad_request(format!(
            "limit is 1 to {ORG_COPIES_MOST}"
        )));
    }
    let doc = node
        .store()
        .load_org(org)
        .ok_or_else(|| Error::not_found(format!("this node has no org {org}")))?;
    if !is_root(node, &doc) {
        return Err(Error::new(
            ErrorKind::Forbidden,
            format!("only the root's node of {org} reads the agent messages of its teams"),
        ));
    }
    let reads = doc.body.teams().map(|place| team_copies(node, org, place));
    let answers = futures_util::future::join_all(reads).await;
    let teams = answers
        .iter()
        .map(|(team, answer)| TeamRead {
            team: team.clone(),
            dropped_early: answer.as_ref().ok().map(|copies| copies.dropped_early),
            unread: answer.as_ref().err().cloned(),
        })
        .collect();
    let copies = answers
        .into_iter()
        .filter_map(|(_, answer)| answer.ok())
        .flat_map(|copies| copies.copies);
    Ok(OrgCopies {
        messages: merged(copies, limit),
        teams,
    })
}

/// One team's copy: from this node for a team it runs, from the team's node otherwise; or why it was not read.
async fn team_copies(
    node: &Node,
    org: &Id,
    place: TeamPlace,
) -> (Id, std::result::Result<TeamCopies, String>) {
    let team = place.id.clone();
    if node.runs_here(org, &team) {
        return (team.clone(), Ok(copies_of(node, org, &team)));
    }
    let path = routes::agent_message_copies(org, &team);
    let auth = sign_team_read(node, org, &place, &path);
    let answer = node
        .peers()
        .get_agent_message_copies(&place.node, &path, &auth)
        .await
        .map_err(|error| match error {
            PeerError::Status { status: 404, .. } => format!(
                "the node of team {team} has no copy to give (it runs an older release, or not the team)"
            ),
            PeerError::Status { status, .. } => {
                format!("the node of team {team} answered {status}")
            }
            PeerError::Unreachable(_) => format!("the node of team {team} could not be reached"),
        });
    (team, answer)
}

/// The copies as one list: a message both its nodes gave is one, with the time it was taken, if either says it; the
/// newest `limit`, oldest first.
fn merged(copies: impl Iterator<Item = CopiedMessage>, limit: usize) -> Vec<CopiedMessage> {
    let mut by_id: BTreeMap<String, CopiedMessage> = BTreeMap::new();
    for copy in copies {
        let id = copy.message.id.as_str().to_owned();
        let is_taken = copy.taken_at.is_some();
        let is_held_untaken = by_id.get(&id).is_some_and(|held| held.taken_at.is_none());
        if !by_id.contains_key(&id) || (is_taken && is_held_untaken) {
            by_id.insert(id, copy);
        }
    }
    let mut all: Vec<CopiedMessage> = by_id.into_values().collect();
    all.sort_by(|one, other| {
        (&one.message.at, one.message.id.as_str())
            .cmp(&(&other.message.at, other.message.id.as_str()))
    });
    let past_limit = all.len().saturating_sub(limit);
    all.into_iter().skip(past_limit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::agent_message::MessageFromAgent;
    use agency_proto::EnvelopeId;

    fn copy(n: u8, at: &str, taken_at: Option<&str>) -> CopiedMessage {
        CopiedMessage {
            message: MessageFromAgent {
                id: EnvelopeId::from_bytes([n; 16]),
                org: Id::parse("acme").unwrap(),
                team: Id::parse("app").unwrap(),
                to: "author".into(),
                from_team: Id::parse("web").unwrap(),
                from: "reviewer".into(),
                text: "hi".into(),
                in_reply_to: None,
                at: at.into(),
            },
            taken_at: taken_at.map(str::to_owned),
        }
    }

    #[test]
    fn a_message_both_nodes_give_is_one_with_its_time_taken_whichever_comes_first() {
        let sent = copy(1, "2026-12-02T10:00:00Z", None);
        let took = copy(1, "2026-12-02T10:00:00Z", Some("2026-12-02T10:00:01Z"));
        for both in [
            vec![sent.clone(), took.clone()],
            vec![took.clone(), sent.clone()],
        ] {
            assert_eq!(merged(both.into_iter(), 10), std::slice::from_ref(&took));
        }
    }

    #[test]
    fn the_newest_up_to_the_limit_oldest_first() {
        let copies = vec![
            copy(3, "2026-12-02T12:00:00Z", None),
            copy(1, "2026-12-02T10:00:00Z", None),
            copy(2, "2026-12-02T11:00:00Z", None),
        ];
        assert_eq!(
            merged(copies.clone().into_iter(), 2),
            [copies[2].clone(), copies[0].clone()]
        );
    }
}
