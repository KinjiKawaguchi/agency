//! The sender's team's node keeps what its agent wrote and tells the addressee's team's node of it. An addressee on
//! this node is handed it at once; one on another node reads it back from here (`serve`). One that looks as if it
//! holds a secret (`secrets::looks_secret`) is held back before it is kept.
use super::{copies, is_kept, is_within, take, SentRecord, SentState, SENT_PER_TEN_MINUTES};
use crate::decisions::Accepted;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::ports::PeerError;
use crate::read_auth::sign_request_for_peer;
use crate::routes;
use agency_proto::agent_message::MessageFromAgent;
use agency_proto::clock::Duration;
use agency_proto::view::VIA_AGENT_KEY;
use agency_proto::{EnvelopeId, Id};

/// What an agent of a team on this node writes: to the agent `to` of `team`, as the agent `from` of `from_team`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outgoing {
    pub from_team: Id,
    pub from: String,
    pub team: Id,
    pub to: String,
    pub text: String,
    pub in_reply_to: Option<EnvelopeId>,
}

/// What became of it: taken by the addressee's node, or kept here because that node could not be reached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sent {
    Taken(EnvelopeId),
    Queued(EnvelopeId),
}

/// Keeps the agent message and tells the addressee's team's node of it. A refusal of that node is the sender's
/// refusal; a node that cannot be reached leaves the message `queued`, which is `Sent::Queued`.
pub async fn send(node: &Node, org: &Id, outgoing: Outgoing) -> Result<Sent> {
    send_with_key(node, org, outgoing, None).await
}

/// `send`, for an agent that wrote with the agent key `agent_key` (a fingerprint): the record and the copy say so.
pub async fn send_with_key(
    node: &Node,
    org: &Id,
    outgoing: Outgoing,
    agent_key: Option<&str>,
) -> Result<Sent> {
    if !node.runs_here(org, &outgoing.from_team) {
        return Err(Error::not_found(format!(
            "team {} does not run on this node",
            outgoing.from_team
        )));
    }
    let doc = node
        .store()
        .load_org(org)?
        .ok_or_else(|| Error::not_found(format!("this node has no org {org}")))?;
    let place = doc
        .body
        .team(&outgoing.team)
        .ok_or_else(|| Error::not_found(format!("{org} has no team {}", outgoing.team)))?;
    let message = MessageFromAgent {
        id: EnvelopeId::from_bytes(node.random()),
        org: org.clone(),
        team: outgoing.team,
        to: outgoing.to,
        from_team: outgoing.from_team,
        from: outgoing.from,
        text: outgoing.text,
        in_reply_to: outgoing.in_reply_to,
        at: node.now_text(),
    };
    message.validate().map_err(Error::bad_request)?;
    if crate::secrets::looks_secret(&message.text) {
        return Err(held(node, &message));
    }
    keep(node, &message, agent_key).await?;
    let answer = deliver(node, &place.node, &message).await;
    settle(node, &message, answer).await
}

/// A message that looks as if it holds a secret goes nowhere and is kept nowhere: the agent is told to write it
/// again without the secret, and the node's log says that one was held, never its text (agency#1947).
fn held(node: &Node, message: &MessageFromAgent) -> Error {
    node.journal().warn(
        "agent-messages",
        &format!(
            "an agent message of {} of team {} to {} of team {} was held back: it looked as if it held a secret, and its text was not kept",
            message.from, message.from_team, message.to, message.team
        ),
    );
    Error::bad_request(
        "your agent message looked as if it held a secret, so it was held back and not sent: write it again without the secret",
    )
}

/// Hands it to the addressee's team: at once when that team runs here, by a notice to `origin` otherwise.
pub(super) async fn deliver(
    node: &Node,
    origin: &str,
    message: &MessageFromAgent,
) -> Result<Accepted> {
    if node.runs_here(&message.org, &message.team) {
        return take::take(node, message.clone()).await;
    }
    notify(node, origin, message).await
}

pub(crate) fn check_rate(
    kept: &[SentRecord],
    team: &Id,
    sender: &str,
    now: agency_proto::clock::OffsetDateTime,
) -> Result<()> {
    let recent = kept
        .iter()
        .filter(|record| &record.message.from_team == team)
        .filter(|record| record.message.from == sender)
        .filter(|record| is_within(&record.message.at, now, Duration::minutes(10)))
        .count();
    if recent >= SENT_PER_TEN_MINUTES {
        return Err(Error::new(
            ErrorKind::TooMany,
            format!(
                "{SENT_PER_TEN_MINUTES} agent messages in the last 10 minutes; write again later"
            ),
        ));
    }
    Ok(())
}

/// Keeps it as `queued`, within the sender's rate, and in the copy for the root.
async fn keep(node: &Node, message: &MessageFromAgent, agent_key: Option<&str>) -> Result<()> {
    let _guard = node.write_lock().lock().await;
    let now = node.now();
    let kept: Vec<SentRecord> = node
        .store()
        .agent_messages_sent(&message.org)?
        .into_iter()
        .filter(|record| is_kept(&record.message.at, now))
        .collect();
    check_rate(&kept, &message.from_team, &message.from, now)?;
    let record = SentRecord {
        message: message.clone(),
        state: SentState::Queued,
        reason: None,
        told_at: Some(node.now_text()),
        tries: 1,
        agent_key: agent_key.map(str::to_owned),
    };
    node.store()
        .save_agent_messages_sent(&message.org, &[kept, vec![record]].concat())?;
    let via = agent_key.map(|_| VIA_AGENT_KEY.to_owned());
    copies::keep_copy(node, message, None, via)
}

/// Tells the addressee's team's node, at the address the org definition gives its team, with a POST signed as a read.
pub(super) async fn notify(
    node: &Node,
    origin: &str,
    message: &MessageFromAgent,
) -> Result<Accepted> {
    let path = routes::agent_notice(&message.org, &message.team, &message.from_team, &message.id);
    let auth = sign_request_for_peer(node, &message.org, origin, "POST", &path)?;
    match node.peers().post_agent_notice(origin, &path, &auth).await {
        Ok(()) => Ok(Accepted::Applied),
        Err(PeerError::Status { status, .. }) => Err(refusal_of(status, message)),
        Err(_) => Err(Error::new(
            ErrorKind::Unavailable,
            "the node of the addressee's team cannot be reached now",
        )),
    }
}

/// What the agent and the sent log are told of the addressee's node's answer: this node's own words by the status,
/// never that node's text. A 429 (the addressee took its share of the hour from this team) and any status that is not
/// a refusal leave the message queued, and it is told again.
fn refusal_of(status: u16, message: &MessageFromAgent) -> Error {
    let team = &message.team;
    match status {
        400 => Error::bad_request(format!(
            "the node of team {team} refused the agent message as malformed"
        )),
        403 | 409 => Error::new(
            ErrorKind::Forbidden,
            format!("the node of team {team} refused the agent message"),
        ),
        404 => Error::not_found(format!(
            "team {team} has no agent {} that takes agent messages",
            message.to
        )),
        429 => Error::new(
            ErrorKind::TooMany,
            format!(
                "{} took its share of agent messages from team {} this hour",
                message.to, message.from_team
            ),
        ),
        _ => Error::new(
            ErrorKind::Unavailable,
            format!("the node of team {team} cannot take the agent message now"),
        ),
    }
}

/// Writes down what became of it, and answers the agent.
pub(super) async fn settle(
    node: &Node,
    message: &MessageFromAgent,
    answer: Result<Accepted>,
) -> Result<Sent> {
    let (state, reason, outcome) = match answer {
        Ok(_) => (SentState::Taken, None, Ok(Sent::Taken(message.id.clone()))),
        Err(error) if is_retold(&error) => (
            SentState::Queued,
            None,
            Ok(Sent::Queued(message.id.clone())),
        ),
        Err(error) => (SentState::Refused, Some(error.message.clone()), Err(error)),
    };
    set_state(node, message, state, reason).await?;
    outcome
}

/// Sets the state of the kept record of `message`.
pub(super) async fn set_state(
    node: &Node,
    message: &MessageFromAgent,
    state: SentState,
    reason: Option<String>,
) -> Result<()> {
    let _guard = node.write_lock().lock().await;
    let records: Vec<SentRecord> = node
        .store()
        .agent_messages_sent(&message.org)?
        .into_iter()
        .map(|record| {
            if record.message.id != message.id {
                return record;
            }
            SentRecord {
                state,
                reason: reason.clone(),
                ..record
            }
        })
        .collect();
    node.store()
        .save_agent_messages_sent(&message.org, &records)
}

/// A failure after which the message stays queued and is told again: the addressee's node cannot take it now, or the
/// addressee took its share of the hour from this team.
pub(super) fn is_retold(error: &Error) -> bool {
    matches!(error.kind, ErrorKind::Unavailable | ErrorKind::TooMany)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written() -> MessageFromAgent {
        MessageFromAgent {
            id: EnvelopeId::from_bytes([1; 16]),
            org: Id::parse("acme").unwrap(),
            team: Id::parse("app").unwrap(),
            to: "author".into(),
            from_team: Id::parse("web").unwrap(),
            from: "reviewer".into(),
            text: "hi".into(),
            in_reply_to: None,
            at: "2026-12-01T12:00:00Z".into(),
        }
    }

    #[test]
    fn each_status_of_the_addressees_node_has_its_own_words_and_kind() {
        let told = |status| {
            let error = refusal_of(status, &written());
            (
                error.kind,
                error.message,
                is_retold(&refusal_of(status, &written())),
            )
        };
        assert_eq!(
            told(400),
            (
                ErrorKind::BadRequest,
                "the node of team app refused the agent message as malformed".into(),
                false
            )
        );
        for status in [403, 409] {
            assert_eq!(
                told(status),
                (
                    ErrorKind::Forbidden,
                    "the node of team app refused the agent message".into(),
                    false
                ),
                "{status}"
            );
        }
        assert_eq!(
            told(404),
            (
                ErrorKind::NotFound,
                "team app has no agent author that takes agent messages".into(),
                false
            )
        );
        assert_eq!(
            told(429),
            (
                ErrorKind::TooMany,
                "author took its share of agent messages from team web this hour".into(),
                true
            )
        );
        for status in [500, 502, 503] {
            assert_eq!(
                told(status),
                (
                    ErrorKind::Unavailable,
                    "the node of team app cannot take the agent message now".into(),
                    true
                ),
                "{status}"
            );
        }
    }
}
