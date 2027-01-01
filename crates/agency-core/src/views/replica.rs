use crate::ports::Sign;
use crate::team_moves::is_same_origin;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::view::AnswersFor;
use agency_proto::TeamView;
use serde::{Deserialize, Serialize};

/// A replica of a team on another node. When a read fails, the previous view stays and only the error is recorded.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Replica {
    pub fetched_at: Option<String>,
    pub tried_at: String,
    pub error: Option<String>,
    /// The reason code of `error`, set by this node from what it saw; left out with no error, and in a replica kept
    /// before the node set it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_code: Option<agency_proto::reason::ReasonCode>,
    pub view: Option<TeamView>,
    /// This node's account's name in the team runtime, as the team's node reported it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewer: Option<String>,
    /// The seats and external parties this node's account answers for in the team, as the team's node
    /// reported them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answers_for: Vec<AnswersFor>,
    /// This node's account owns the team on that node, and may write to its agents, as the team's node reported it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub may_message: bool,
    /// With `may_message`: the key custodies the team's node takes messages from; empty while it takes none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takes_custody: Vec<agency_proto::Custody>,
    /// The team's participants that are agents of the org, as the team's node named them; read through
    /// `join_agents`, which keeps only those this node's definition puts in the team's reach.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agent_parties: Vec<agency_proto::view::AgentParty>,
    /// The team's participants that are people of the org, as the team's node named them; read through
    /// `known_person_parties`, which keeps only those this node's definition puts in the team.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub person_parties: Vec<agency_proto::view::PersonParty>,
    /// How many reads in a row have failed; 0 once one succeeds. The next read waits as the outbox does
    /// (`outbox::BACKOFF_SECONDS`), counted from `tried_at`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub failures: u32,
    /// When the first of those failed reads was made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failing_since: Option<String>,
    /// Of which node the last read was made, and since when that node gives no answer at all. Left out while that is not
    /// known (`next_last_read`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_read: Option<LastRead>,
    /// The last read ended in the team's node answering 404: it runs no such team. While no view is held, the view route
    /// answers 404 and not 503, since reading again changes nothing until the org places the team on a node that runs it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_not_found: bool,
    /// The tag the team's node gave the answer this replica holds (`FederatedView::tag`), sent back to a node that
    /// lists `viewUnchanged` so that it answers `304` while nothing changed. Left out when the node gave none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// The requests on the team's turn that this node's account is in talk about, from a team's node that lists
    /// `peerRequestTalk`; no view of another node holds them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub talk: Vec<agency_proto::view::Request>,
}

/// The last read of a team, as it speaks of the node it was made of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastRead {
    /// That node's origin: the org may have placed the team elsewhere since.
    pub node: String,
    /// When the first of the reads in a row was made that got no answer of that node's at all; none while it answers,
    /// with an error too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub silent_since: Option<String>,
}

fn is_zero(count: &u32) -> bool {
    *count == 0
}

impl Replica {
    /// What is known of the node at `origin` after a read of it at `now` that it answered, with an error too, or did
    /// not (`sign`).
    pub(crate) fn next_last_read(&self, origin: &str, sign: Sign, now: &str) -> Option<LastRead> {
        let read = |silent_since| LastRead {
            node: origin.to_owned(),
            silent_since,
        };
        match (sign, &self.last_read) {
            (Sign::Answered, _) => Some(read(None)),
            (Sign::Nothing, _) => None,
            (Sign::Silent, Some(last)) if is_same_origin(&last.node, origin) => {
                let since = last.silent_since.clone();
                Some(read(since.or_else(|| Some(now.to_owned()))))
            }
            // The reads that failed before say nothing of when its silence began: unknown until it answers.
            (Sign::Silent, None) if self.failures > 0 => None,
            (Sign::Silent, _) => Some(read(Some(now.to_owned()))),
        }
    }

    /// When the team's node is read next: at once after a success, else after the backoff for the failures so far.
    pub fn next_read_at(&self) -> Option<OffsetDateTime> {
        if self.failures == 0 {
            return None;
        }
        let steps = &crate::outbox::BACKOFF_SECONDS;
        let wait = steps[(self.failures as usize - 1).min(steps.len() - 1)];
        clock::parse(&self.tried_at).map(|tried| tried + Duration::seconds(wait))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::reason::ReasonCode;

    #[test]
    fn the_code_of_an_error_is_kept_with_it_and_left_out_with_none() {
        let failed = Replica {
            error: Some("the node answered 500".into()),
            error_code: Some(ReasonCode::Refused),
            ..Replica::default()
        };
        let kept = serde_json::to_value(&failed).unwrap();
        assert_eq!(kept["errorCode"], "refused");
        let read: Replica = serde_json::from_value(kept).unwrap();
        assert_eq!(read.error_code, Some(ReasonCode::Refused));

        let well = serde_json::to_value(Replica::default()).unwrap();
        assert!(well.get("errorCode").is_none(), "{well}");
        let before: Replica = serde_json::from_value(
            serde_json::json!({ "triedAt": "2026-12-04T10:00:00Z", "error": "no answer" }),
        )
        .unwrap();
        assert_eq!(before.error_code, None, "a replica kept before the code");
    }
}
