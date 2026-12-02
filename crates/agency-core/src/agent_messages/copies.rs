//! The copy of the agent messages for the org's root (agency#1373): each node keeps the agent messages its teams' agents
//! wrote and took, with their text, for 7 days, and gives a team's to a signed read by the org's root account only. The
//! copy is a read: nothing here tells a session of it.
use crate::error::Result;
use crate::node::Node;
use crate::read_auth::{verify_read_once, ReadAuth};
use crate::{routes, unseen};
use agency_proto::agent_message::MessageFromAgent;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::Id;
use serde::{Deserialize, Serialize};

/// How long a node keeps an agent message in the copy, from its `at`.
pub const COPY_DAYS: i64 = 7;
/// The most agent messages a node keeps in the copy of one org: past it, the oldest go first.
pub const COPIES_PER_ORG: usize = 1000;
/// The most agent messages one read of a team's copy gives: the newest.
pub const COPIES_PER_READ: usize = 200;

/// An agent message an agent of a team on this node wrote or took, and when this node's runtime took it, if it did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CopiedMessage {
    pub message: MessageFromAgent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_at: Option<String>,
}

/// Adds `message` to the copy of its org, or, for one it holds, notes `taken_at`. The caller holds the write lock.
pub(super) fn keep_copy(
    node: &Node,
    message: &MessageFromAgent,
    taken_at: Option<String>,
) -> Result<()> {
    let kept = node.store().agent_message_copies(&message.org);
    let is_held = kept.iter().any(|copy| copy.message.id == message.id);
    let copies: Vec<CopiedMessage> = if is_held {
        kept.into_iter()
            .map(|copy| match (&taken_at, copy.message.id == message.id) {
                (Some(_), true) => CopiedMessage {
                    taken_at: taken_at.clone(),
                    ..copy
                },
                _ => copy,
            })
            .collect()
    } else {
        let copy = CopiedMessage {
            message: message.clone(),
            taken_at,
        };
        [kept, vec![copy]].concat()
    };
    node.store()
        .save_agent_message_copies(&message.org, &pruned(copies, node.now()))
}

/// What is still kept at `now`: the copies of the last 7 days, and of those at most the newest 1000.
fn pruned(copies: Vec<CopiedMessage>, now: OffsetDateTime) -> Vec<CopiedMessage> {
    let recent: Vec<CopiedMessage> = copies
        .into_iter()
        .filter(|copy| {
            clock::parse(&copy.message.at).is_some_and(|at| now - at <= Duration::days(COPY_DAYS))
        })
        .collect();
    let past_cap = recent.len().saturating_sub(COPIES_PER_ORG);
    recent.into_iter().skip(past_cap).collect()
}

/// The copy of `team`'s agent messages on this node, to a signed read by the org's root account: what its agents wrote,
/// and what its agents took, the newest 200, oldest first. Any other reader, and a team that does not run here, get
/// the 404 of every federation route.
pub fn read_copies(
    node: &Node,
    org: &Id,
    team: &Id,
    auth: &ReadAuth,
) -> Result<Vec<CopiedMessage>> {
    let path = routes::agent_message_copies(org, team);
    let doc = node.store().load_org(org);
    let definition = doc.as_ref().map(|doc| &doc.body);
    let reader = verify_read_once(
        node,
        definition,
        node.runs_here(org, team),
        auth,
        "GET",
        &path,
    )?;
    let is_root = definition.is_some_and(|definition| definition.root.account == reader.account);
    if !is_root {
        return Err(unseen::refused_member(format!(
            "a read by {} of the agent messages of team {team}, which only the root's account reads",
            reader.id
        )));
    }
    Ok(copies_of(node, org, team))
}

/// What the agents of `team` wrote and took, the newest 200, oldest first.
pub fn copies_of(node: &Node, org: &Id, team: &Id) -> Vec<CopiedMessage> {
    let of_team: Vec<CopiedMessage> = node
        .store()
        .agent_message_copies(org)
        .into_iter()
        .filter(|copy| {
            &copy.message.from_team == team
                || (&copy.message.team == team && copy.taken_at.is_some())
        })
        .collect();
    let past_cap = of_team.len().saturating_sub(COPIES_PER_READ);
    of_team.into_iter().skip(past_cap).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::EnvelopeId;

    fn written_at(n: u8, at: &str) -> CopiedMessage {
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
            taken_at: None,
        }
    }

    #[test]
    fn a_copy_is_kept_seven_days_from_its_time() {
        let now = clock::parse("2026-12-08T12:00:00Z").unwrap();
        let kept = pruned(
            vec![
                written_at(1, "2026-12-01T11:59:59Z"),
                written_at(2, "2026-12-01T12:00:00Z"),
                written_at(3, "2026-12-08T11:00:00Z"),
            ],
            now,
        );
        let ids: Vec<EnvelopeId> = kept.into_iter().map(|copy| copy.message.id).collect();
        assert_eq!(
            ids,
            [
                EnvelopeId::from_bytes([2; 16]),
                EnvelopeId::from_bytes([3; 16])
            ]
        );
    }

    #[test]
    fn past_a_thousand_the_oldest_go_first() {
        let now = clock::parse("2026-12-08T12:00:00Z").unwrap();
        let copies: Vec<CopiedMessage> = (0..=COPIES_PER_ORG)
            .map(|n| written_at((n % 251) as u8, "2026-12-08T11:00:00Z"))
            .collect();
        let first_kept = copies[1].clone();
        let kept = pruned(copies, now);
        assert_eq!(kept.len(), COPIES_PER_ORG);
        assert_eq!(kept[0], first_kept);
    }
}
