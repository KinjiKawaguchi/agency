//! The member's home node reads its own entries of a team on another node from that team's node
//! (`GET /fed/v1/teams/<org>/<team>/conversations`), checks them as the team's node checked its runtime's, and takes
//! them in under the same rules (`merge_runtime`) against its own copies of the messages it sent (RED-73): an entry can
//! move a message this node sent from `queued`, and add the agent's reply to messages this node sent, and nothing else.
//! A message's words are never taken from the team's node, and an entry about a message this node never sent is
//! dropped, so nothing the team's node says is shown as the member's own.
use super::{
    merge_runtime, store, Cadence, ConversationMarks, RuntimeRead, FAILED_WAITS_SECONDS,
    FLOOR_SECONDS,
};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::ports::PeerError;
use crate::read_auth::sign_team_read;
use crate::routes;
use agency_proto::conversation::{ConversationFeed, MAX_FEED_LIMIT};
use agency_proto::Id;

/// How often a team's node is read for a team with recent entries and no reply waited for: with the replica pass.
pub const TEAM_NODE_RECENT_EVERY_SECONDS: u64 = 30;

/// Whether a team on another node is read now: every `FLOOR_SECONDS` while a reply is waited for (the team's node holds
/// no answer open), with the replica pass for a team with recent entries, never for one with none; after failed reads
/// it waits as a runtime read does. `since_last` is the seconds since the last read ended (none before the first).
pub fn is_team_node_due(cadence: Cadence, since_last: Option<u64>, failures: u32) -> bool {
    let pause = match failures {
        0 => FLOOR_SECONDS,
        n => FAILED_WAITS_SECONDS[(n as usize - 1).min(FAILED_WAITS_SECONDS.len() - 1)],
    };
    if since_last.is_some_and(|seconds| seconds < pause) {
        return false;
    }
    match cadence {
        Cadence::Waiting => true,
        Cadence::Recent => {
            since_last.is_none_or(|seconds| seconds >= TEAM_NODE_RECENT_EVERY_SECONDS)
        }
        Cadence::Quiet => false,
    }
}

/// The most pages read at once when the team's node says its answer was cut.
const MOST_PAGES: usize = 10;

/// Reads the member's own entries of a team on another node after the cursor the team's node gave last.
pub async fn read_team_node(node: &Node, org: &Id, team: &Id) -> Result<RuntimeRead> {
    let doc = crate::orgs::load(node, org)?;
    let place = doc
        .body
        .team(team)
        .ok_or_else(|| Error::not_found("not found"))?;
    let mut read = RuntimeRead::default();
    for _ in 0..MOST_PAGES {
        let marks = node.store().conversation_marks(org, team)?;
        let after = marks
            .team_node_cursor
            .as_deref()
            .and_then(|cursor| cursor.parse::<u64>().ok());
        let path = routes::conversations(org, team, after, MAX_FEED_LIMIT);
        let auth = sign_team_read(node, org, &place, &path)?;
        let given = node
            .peers()
            .get_conversations(&place.node, &path, &auth)
            .await;
        node.heard().note(&place.node, &given, node.now());
        let feed = given.map_err(unanswered)?;
        checked(&feed, org, team)?;
        let _intake = node.intake();
        let kept = crate::strict_records::conversation_to_keep(node, org, team)?;
        let merged = merge_runtime(kept, &feed.entries, node.now());
        read = read.and(&merged);
        store(node, org, team, merged.records)?;
        let marks = ConversationMarks {
            team_node_cursor: Some(feed.cursor.clone()),
            read_at: Some(node.now_text()),
            ..node.store().conversation_marks(org, team)?
        };
        node.store().save_conversation_marks(org, team, &marks)?;
        if !feed.truncated {
            break;
        }
    }
    Ok(read)
}

/// The team's node's answer, checked as a runtime's is: a feed of that team, within the limits, each entry well formed
/// (no text on a message's entry, a reply's text under the rule of a message's).
fn checked(feed: &ConversationFeed, org: &Id, team: &Id) -> Result<()> {
    feed.check(org, team, MAX_FEED_LIMIT).map_err(|why| {
        Error::new(
            ErrorKind::Unavailable,
            format!("the team's node sent conversations that fail their check: {why}"),
        )
    })
}

/// A read the team's node did not answer, in this node's words only: the status, never the peer's text.
fn unanswered(error: PeerError) -> Error {
    let why = match error {
        PeerError::Status { status, .. } => format!("it answered {status}"),
        PeerError::Unreachable(_) | PeerError::Unread(_) | PeerError::NotConnected(_) => {
            "it could not be reached".to_owned()
        }
    };
    Error::new(
        ErrorKind::Unavailable,
        format!("the team's node did not give its conversations: {why}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The member's copy is written by `keep_message` and the outbox's `settled` under the intake, and here: the read of
    /// the records, their merge and their store are under it too, or one write could undo another.
    #[test]
    fn the_merge_of_the_team_nodes_entries_is_made_under_the_intake() {
        let source = include_str!("team_node_read.rs");
        let body = &source[source.find("pub async fn read_team_node").unwrap()..];
        let body = &body[..body.find("\n}\n").unwrap()];
        let locked = body
            .find("let _intake = node.intake();")
            .expect("read_team_node takes the intake");
        let read = body.find("conversation_to_keep(node, org, team)").unwrap();
        let stored = body.find("store(node, org, team, merged.records)").unwrap();
        assert!(
            locked < read && read < stored,
            "the intake is taken before the records are read and stored"
        );
    }

    #[test]
    fn a_team_node_is_read_every_two_seconds_while_a_reply_is_waited_for_and_with_the_replica_pass_otherwise(
    ) {
        assert!(is_team_node_due(Cadence::Waiting, None, 0));
        assert!(!is_team_node_due(Cadence::Waiting, Some(1), 0));
        assert!(is_team_node_due(Cadence::Waiting, Some(2), 0));
        assert!(
            !is_team_node_due(Cadence::Waiting, Some(14), 3),
            "15 s after the third failure"
        );
        assert!(is_team_node_due(Cadence::Recent, None, 0));
        assert!(!is_team_node_due(Cadence::Recent, Some(29), 0));
        assert!(is_team_node_due(Cadence::Recent, Some(30), 0));
        assert!(!is_team_node_due(Cadence::Quiet, None, 0));
    }
}
