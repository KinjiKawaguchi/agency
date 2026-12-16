//! The pass that tells the addressee's team's node again of what is still queued: the node could not be reached, or
//! its runtime could not take it now, or the addressee had taken its share of the hour from this team. A message is
//! told until it is taken, refused or an hour old; then it is `expired`, and never told again.
//!
//! Each telling costs the addressee's node a signature check, a read-back and a look at its runtime, so the pass is
//! paced: a message waits 30 seconds after it was last told, doubling with each try up to 10 minutes; and once a
//! notice ends in 429 for a pair of sender team and addressee, the rest of that pair waits for the next pass.
use super::send::{deliver, set_state, settle};
use super::{Sent, SentRecord, SentState};
use crate::agent_keys::{self, mapping_here};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use agency_proto::agent_message::MessageFromAgent;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::Id;
use std::collections::BTreeSet;

/// The wait before the first telling again, which doubles with each try.
pub const FIRST_WAIT_SECONDS: i64 = 30;
/// The longest wait between two tellings.
pub const LONGEST_WAIT_SECONDS: i64 = 10 * 60;

/// What one pass did: how many it told (and of those, how many were taken, are still queued, or were refused), how many
/// expired, and how many it left for a later pass (their wait is not over, or their pair had a 429 in this pass).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Retold {
    pub told: usize,
    pub taken: usize,
    pub queued: usize,
    pub refused: usize,
    pub expired: usize,
    pub waiting: usize,
}

/// Whether a message told `tries` times, last at `told_at`, is due to be told again at `now`.
fn is_due(record: &SentRecord, now: OffsetDateTime) -> bool {
    let doubled = 1_i64 << record.tries.saturating_sub(1).min(16);
    let wait = Duration::seconds((FIRST_WAIT_SECONDS * doubled).min(LONGEST_WAIT_SECONDS));
    record
        .told_at
        .as_deref()
        .and_then(clock::parse)
        .is_none_or(|told| now - told >= wait)
}

/// Tells again every queued agent message of every org this node runs a team of that is due, oldest first: the orgs of
/// the teams it serves, and those its `config.json` names a team of, so that a definition that cannot be read fails the
/// pass instead of leaving the org out.
pub async fn retell_due(node: &Node) -> Result<Retold> {
    let served = node.served_teams().teams.into_iter().map(|team| team.org);
    let named = node.config().teams.into_iter().map(|team| team.org);
    let orgs: BTreeSet<Id> = served.chain(named).collect();
    let mut retold = Retold::default();
    for org in orgs {
        retell_org(node, &org, &mut retold).await?;
    }
    Ok(retold)
}

async fn retell_org(node: &Node, org: &Id, retold: &mut Retold) -> Result<()> {
    let queued: Vec<SentRecord> = node
        .store()
        .agent_messages_sent(org)?
        .into_iter()
        .filter(|record| record.state == SentState::Queued)
        .collect();
    // The keys a grant holds now: a message written with any other is refused. Unread, no such message is told.
    let holding = node
        .store()
        .agent_keys()
        .map(|grants| agent_keys::holding(&grants, node.now()));
    // The pairs of sender team and addressee whose addressee answered 429 in this pass.
    let mut full: BTreeSet<(Id, Id, String)> = BTreeSet::new();
    for record in queued {
        let message = record.message.clone();
        if message.is_expired(node.now()) {
            set_state(node, &message, SentState::Expired, None).await?;
            retold.expired += 1;
            continue;
        }
        if let Some(reason) = removed_end(node, &message)? {
            set_state(node, &message, SentState::Refused, Some(reason.into())).await?;
            retold.refused += 1;
            continue;
        }
        match key_holds(&record, &holding) {
            Some(true) => {}
            Some(false) => {
                set_state(node, &message, SentState::Refused, Some(KEY_GONE.into())).await?;
                retold.refused += 1;
                continue;
            }
            None => {
                retold.waiting += 1;
                continue;
            }
        }
        let pair = (
            message.from_team.clone(),
            message.team.clone(),
            message.to.clone(),
        );
        if full.contains(&pair) || !is_due(&record, node.now()) {
            retold.waiting += 1;
            continue;
        }
        mark_told(node, &record).await?;
        retold.told += 1;
        let place = node
            .store()
            .load_org(org)?
            .and_then(|doc| doc.body.team(&message.team));
        let answer = match place {
            Some(place) => deliver(node, &place.node, &message).await,
            None => Err(Error::not_found(format!(
                "{org} has no team {}",
                message.team
            ))),
        };
        if matches!(&answer, Err(error) if error.kind == ErrorKind::TooMany) {
            full.insert(pair);
        }
        match settle(node, &message, answer).await {
            Ok(Sent::Taken(_)) => retold.taken += 1,
            Ok(Sent::Queued(_)) => retold.queued += 1,
            Err(_) => retold.refused += 1,
        }
    }
    Ok(())
}

/// Why a message from an agent the org no longer has is refused.
pub const SENDER_REMOVED: &str = "the agent that wrote it is no longer in the org";
/// Why a message to an agent the org no longer has is refused.
pub const ADDRESSEE_REMOVED: &str = "the agent it is for is no longer in the org";

/// Why `message` is not told again when the org has taken its sender or its addressee out (by the team's `people`, on a
/// team this node runs): the sender's, first.
fn removed_end(node: &Node, message: &MessageFromAgent) -> Result<Option<&'static str>> {
    let removed = |team: &Id, name: &str| {
        mapping_here(node, &message.org, team, name).map(|mapping| mapping.is_removed())
    };
    Ok(if removed(&message.from_team, &message.from)? {
        Some(SENDER_REMOVED)
    } else if removed(&message.team, &message.to)? {
        Some(ADDRESSEE_REMOVED)
    } else {
        None
    })
}

/// Why a message written with an agent key that no longer holds a grant is refused.
pub const KEY_GONE: &str = "the agent key it was written with was revoked or has expired";

/// Whether the key `record` was written with still holds a grant: true for one written without a key, `None` when the
/// grants could not be read.
fn key_holds(record: &SentRecord, holding: &Result<BTreeSet<String>>) -> Option<bool> {
    let Some(fingerprint) = &record.agent_key else {
        return Some(true);
    };
    holding
        .as_ref()
        .ok()
        .map(|holding| holding.contains(fingerprint))
}

/// Notes that the message is told now, once more.
async fn mark_told(node: &Node, told: &SentRecord) -> Result<()> {
    let _guard = node.write_lock().lock().await;
    let records: Vec<SentRecord> = node
        .store()
        .agent_messages_sent(&told.message.org)?
        .into_iter()
        .map(|record| {
            if record.message.id != told.message.id {
                return record;
            }
            SentRecord {
                told_at: Some(node.now_text()),
                tries: record.tries.saturating_add(1),
                ..record
            }
        })
        .collect();
    node.store()
        .save_agent_messages_sent(&told.message.org, &records)
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::agent_message::MessageFromAgent;
    use agency_proto::EnvelopeId;

    fn told(tries: u32) -> SentRecord {
        SentRecord {
            agent_key: None,
            message: MessageFromAgent {
                id: EnvelopeId::from_bytes([1; 16]),
                org: Id::parse("acme").unwrap(),
                team: Id::parse("app").unwrap(),
                to: "author".into(),
                from_team: Id::parse("web").unwrap(),
                from: "reviewer".into(),
                text: "hi".into(),
                in_reply_to: None,
                at: "2026-12-01T12:00:00Z".into(),
            },
            state: SentState::Queued,
            reason: None,
            told_at: Some("2026-12-01T12:00:00Z".into()),
            tries,
        }
    }

    /// The first moment it is due: exactly that many seconds after it was told.
    fn due_after(tries: u32) -> i64 {
        let at = clock::parse("2026-12-01T12:00:00Z").unwrap();
        let record = told(tries);
        let seconds = (0..=LONGEST_WAIT_SECONDS + 1)
            .find(|seconds| is_due(&record, at + Duration::seconds(*seconds)))
            .unwrap();
        assert!(!is_due(&record, at + Duration::seconds(seconds - 1)));
        seconds
    }

    #[test]
    fn the_wait_doubles_from_thirty_seconds_and_stops_at_ten_minutes() {
        assert_eq!(
            [1, 2, 3, 4, 5, 6, 7, 12, 40].map(due_after),
            [30, 60, 120, 240, 480, 600, 600, 600, 600]
        );
    }

    #[test]
    fn a_message_never_told_is_due_at_once() {
        let record = SentRecord {
            told_at: None,
            ..told(0)
        };
        assert!(is_due(
            &record,
            clock::parse("2026-12-01T12:00:00Z").unwrap()
        ));
    }
}
