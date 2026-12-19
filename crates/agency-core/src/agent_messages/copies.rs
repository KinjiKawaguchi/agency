//! The copy of the agent messages for the org's root (agency#1373): each node keeps the agent messages its teams' agents
//! wrote and took, with their text, for 7 days, and gives a team's to a signed read by the org's root account only. The
//! copy is a read: nothing here tells a session of it.
use crate::error::Result;
use crate::node::Node;
use crate::read_auth::{verify_read_once, ReadAuth};
use crate::{routes, unseen};
use agency_proto::agent_message::MessageFromAgent;
use agency_proto::Id;
use prune::{dropped_early, pruned, tallied, Pruned};
use serde::{Deserialize, Serialize};

mod prune;

/// How long a node keeps an agent message in the copy, from its `at`.
pub const COPY_DAYS: i64 = 7;
/// The most agent messages a node keeps of what one team's agents wrote, and of what one team's agents took here: past
/// it, that team's oldest go first, so a busy team pushes out only its own.
pub const COPIES_PER_TEAM: usize = 1000;
/// The most agent messages one read of a team's copy gives: the newest.
pub const COPIES_PER_READ: usize = 200;

/// An agent message an agent of a team on this node wrote or took, and when this node's runtime took it, if it did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CopiedMessage {
    pub message: MessageFromAgent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_at: Option<String>,
    /// How the sender's node took it from its agent, as a request's `via` says it: `agent-key` for one written with an
    /// agent key. Only the sender's node says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
}

/// A team's copy as its node gives it to the root: the newest 200, oldest first, and how many of the team's copies the
/// cap dropped in the last 7 days, before their time (so the root knows its week of that team is short).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamCopies {
    pub copies: Vec<CopiedMessage>,
    pub dropped_early: u64,
}

/// How many copies of `team` the cap dropped on `day` (`YYYY-MM-DD`, UTC).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DroppedCopies {
    pub team: Id,
    pub day: String,
    pub count: u64,
}

/// Adds `message` to the copy of its org, with `via`, or, for one it holds, notes `taken_at`. The caller holds the
/// write lock.
pub(super) fn keep_copy(
    node: &Node,
    message: &MessageFromAgent,
    taken_at: Option<String>,
    via: Option<String>,
) -> Result<()> {
    let kept = node.store().agent_message_copies(&message.org)?;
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
            via,
        };
        [kept, vec![copy]].concat()
    };
    let Pruned { kept, dropped } = pruned(copies, node.now());
    if !dropped.is_empty() {
        let tally = node.store().agent_message_copies_dropped(&message.org)?;
        node.store().save_agent_message_copies_dropped(
            &message.org,
            &tallied(tally, &dropped, node.now()),
        )?;
    }
    node.store().save_agent_message_copies(&message.org, &kept)
}

/// The copy of `team`'s agent messages on this node (`copies_of`), to a signed read by the org's root account. Any other
/// reader, and a team that does not run here, get
/// the 404 of every federation route.
pub fn read_copies(node: &Node, org: &Id, team: &Id, auth: &ReadAuth) -> Result<TeamCopies> {
    let path = routes::agent_message_copies(org, team);
    let doc = crate::unseen::stored_definition(node, org)?;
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
    copies_of(node, org, team)
}

/// What the agents of `team` wrote and took, the newest 200, oldest first, and how many the cap dropped early.
pub fn copies_of(node: &Node, org: &Id, team: &Id) -> Result<TeamCopies> {
    let of_team: Vec<CopiedMessage> = node
        .store()
        .agent_message_copies(org)?
        .into_iter()
        .filter(|copy| {
            &copy.message.from_team == team
                || (&copy.message.team == team && copy.taken_at.is_some())
        })
        .collect();
    let past_cap = of_team.len().saturating_sub(COPIES_PER_READ);
    let tally = node.store().agent_message_copies_dropped(org)?;
    Ok(TeamCopies {
        copies: of_team.into_iter().skip(past_cap).collect(),
        dropped_early: dropped_early(&tally, team, node.now()),
    })
}
