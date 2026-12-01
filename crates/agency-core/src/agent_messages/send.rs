//! The sender's team's node keeps what its agent wrote and tells the addressee's team's node of it. An addressee on
//! this node is handed it at once; one on another node reads it back from here (`serve`).
use super::{is_kept, is_within, take, SentRecord, SentState, SENT_PER_TEN_MINUTES};
use crate::decisions::Accepted;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::ports::PeerError;
use crate::read_auth::sign_request_for_peer;
use crate::routes;
use agency_proto::agent_message::MessageFromAgent;
use agency_proto::clock::Duration;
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
    if !node.runs_here(org, &outgoing.from_team) {
        return Err(Error::not_found(format!(
            "team {} does not run on this node",
            outgoing.from_team
        )));
    }
    let doc = node
        .store()
        .load_org(org)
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
    keep(node, &message).await?;
    let answer = if node.runs_here(org, &message.team) {
        take::take(node, message.clone()).await
    } else {
        notify(node, &place.node, &message).await
    };
    settle(node, &message, answer).await
}

/// Keeps it as `queued`, within the sender's rate.
async fn keep(node: &Node, message: &MessageFromAgent) -> Result<()> {
    let _guard = node.write_lock().lock().await;
    let now = node.now();
    let kept: Vec<SentRecord> = node
        .store()
        .agent_messages_sent(&message.org)
        .into_iter()
        .filter(|record| is_kept(&record.message.at, now))
        .collect();
    let recent = kept
        .iter()
        .filter(|record| record.message.from_team == message.from_team)
        .filter(|record| record.message.from == message.from)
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
    let record = SentRecord {
        message: message.clone(),
        state: SentState::Queued,
        reason: None,
    };
    node.store()
        .save_agent_messages_sent(&message.org, &[kept, vec![record]].concat())
}

/// Tells the addressee's team's node, at the address the org definition gives its team, with a POST signed as a read.
async fn notify(node: &Node, origin: &str, message: &MessageFromAgent) -> Result<Accepted> {
    let path = routes::agent_notice(&message.org, &message.team, &message.from_team, &message.id);
    let auth = sign_request_for_peer(node, &message.org, origin, "POST", &path);
    match node.peers().post_agent_notice(origin, &path, &auth).await {
        Ok(()) => Ok(Accepted::Applied),
        Err(PeerError::Status { status, message }) if is_refusal(status) => {
            Err(Error::new(refusal_kind(status), message))
        }
        Err(error) => Err(Error::new(
            ErrorKind::Unavailable,
            format!("the node of the addressee's team cannot take it now: {error}"),
        )),
    }
}

/// A status the addressee's node gives a message it will not take however often it is sent.
fn is_refusal(status: u16) -> bool {
    matches!(status, 400 | 403 | 404 | 409 | 429)
}

fn refusal_kind(status: u16) -> ErrorKind {
    match status {
        400 => ErrorKind::BadRequest,
        403 => ErrorKind::Forbidden,
        404 => ErrorKind::NotFound,
        409 => ErrorKind::Conflict,
        _ => ErrorKind::TooMany,
    }
}

/// Writes down what became of it, and answers the agent.
async fn settle(node: &Node, message: &MessageFromAgent, answer: Result<Accepted>) -> Result<Sent> {
    let (state, reason, outcome) = match answer {
        Ok(_) => (SentState::Taken, None, Ok(Sent::Taken(message.id.clone()))),
        Err(error) if error.kind == ErrorKind::Unavailable => (
            SentState::Queued,
            None,
            Ok(Sent::Queued(message.id.clone())),
        ),
        Err(error) => (SentState::Refused, Some(error.message.clone()), Err(error)),
    };
    let _guard = node.write_lock().lock().await;
    let records: Vec<SentRecord> = node
        .store()
        .agent_messages_sent(&message.org)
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
        .save_agent_messages_sent(&message.org, &records)?;
    outcome
}
