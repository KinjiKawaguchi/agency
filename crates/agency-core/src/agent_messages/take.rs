//! The addressee's team's node takes an agent message, in this order: the notice's signature by a member or a node
//! account of the org, and that the team runs here (every failure so far is the 404 of every federation route); that
//! the sender's team is another team of the org; that its id was not taken before; the message as the node the org
//! definition places the sender's team on gives it back, and its freshness; that the runtime offers the addressee;
//! and the addressee's rate. Only then is the runtime given its words.
use super::{copies, is_kept, is_within, TakenRecord, TAKEN_PER_TEAM_PER_HOUR};
use crate::config::HostedTeam;
use crate::decisions::Accepted;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::ports::PeerError;
use crate::read_auth::{sign_team_read, verify_read_once, ReadAuth};
use crate::routes;
use agency_proto::agent_message::{MessageFromAgent, RuntimeMessageFromAgent};
use agency_proto::clock::Duration;
use agency_proto::org::TeamPlace;
use agency_proto::{EnvelopeId, Id, Timestamp};

/// The notice that `from_team`'s agent wrote the agent message `id` to an agent of `team`, a team on this node.
pub async fn accept_notice(
    node: &Node,
    org: &Id,
    team: &Id,
    from_team: &Id,
    id: &EnvelopeId,
    auth: &ReadAuth,
) -> Result<Accepted> {
    let path = routes::agent_notice(org, team, from_team, id);
    let doc = crate::unseen::stored_definition(node, org);
    let definition = doc.as_ref().map(|doc| &doc.body);
    // A team that moved away is still read as here until the read is verified, so that its refusal names where it went.
    // Without a definition the read is refused whatever it reads, so where the team went is asked only with one: a
    // stored state this node cannot read is never asked again before the read is refused (agency#5055).
    let is_here = node.runs_here(org, team)
        || (definition.is_some() && node.team_moved_to(org, team)?.is_some());
    verify_read_once(node, definition, is_here, auth, "POST", &path)?;
    let definition = definition.ok_or_else(|| Error::internal("the org's definition is gone"))?;
    crate::team_moves::refuse_if_moved_away(node, org, team)?;
    if from_team == team {
        return Err(Error::bad_request(
            "an agent of the same team is written to through its harness",
        ));
    }
    let place = definition
        .team(from_team)
        .ok_or_else(|| Error::bad_request(format!("{org} has no team {from_team}")))?;
    if crate::strict_records::is_message_taken(node, id)? {
        return copy_of(node, org, team, id);
    }
    let message = read_from(node, org, &place, id).await?;
    let is_misplaced = &message.id != id
        || &message.org != org
        || &message.team != team
        || &message.from_team != from_team;
    if is_misplaced {
        return Err(Error::bad_request(
            "the agent message the sender's node gave back is not the one named",
        ));
    }
    take(node, message).await
}

/// The message as the node the definition places the sender's team on gives it back.
async fn read_from(
    node: &Node,
    org: &Id,
    place: &TeamPlace,
    id: &EnvelopeId,
) -> Result<MessageFromAgent> {
    let from_team = &place.id;
    let path = routes::agent_message(org, from_team, id);
    let auth = sign_team_read(node, org, place, &path)?;
    match node
        .peers()
        .get_agent_message(&place.node, &path, &auth)
        .await
    {
        Ok(message) => Ok(message),
        Err(PeerError::Status { status: 404, .. }) => Err(Error::not_found(format!(
            "the node of team {from_team} holds no such agent message"
        ))),
        Err(error) => Err(Error::new(
            ErrorKind::Unavailable,
            format!("the node of team {from_team} did not give the agent message back: {error}"),
        )),
    }
}

/// Checks a message whose sender is known (read back, or written on this node) and hands it to the runtime of its
/// team, which runs here. The runtime call is made without the node's write lock, so the id is taken and the record
/// kept under the lock first: a copy is a duplicate at once, and messages that come together still stop at the rate.
pub(super) async fn take(node: &Node, message: MessageFromAgent) -> Result<Accepted> {
    message.validate().map_err(Error::bad_request)?;
    if !message.is_fresh(node.now()) {
        return Err(Error::bad_request(
            "the agent message expired, or its time is too far ahead",
        ));
    }
    // A sender's node from before agency#1947 does not hold one back: this node does not hand it on.
    if crate::secrets::looks_secret(&message.text) {
        return Err(Error::bad_request(
            "the agent message looked as if it held a secret, so it is not handed to the agent",
        ));
    }
    let hosted = node
        .hosted(&message.org, &message.team)
        .ok_or_else(|| Error::not_found(format!("team {} does not run here", message.team)))?;
    crate::conversations::check_agent(node, &hosted, &message.to).await?;
    if let Some(copy) = reserve(node, &message).await? {
        return copy;
    }
    let expires_at = message
        .expires_at()
        .and_then(|at| Timestamp::parse(&agency_proto::clock::format(at)).ok())
        .ok_or_else(|| Error::bad_request("malformed time"))?;
    let handed = RuntimeMessageFromAgent {
        message: message.clone(),
        expires_at,
    };
    match node.runtime().agent_message(&hosted, handed).await {
        Ok(()) => {
            mark_handed(node, &message).await?;
            Ok(Accepted::Applied)
        }
        Err(refusal) => Err(settle_refusal(node, &hosted, &message, refusal).await?),
    }
}

/// What a copy of a taken id is told: `duplicate` once the runtime took it or it was refused, and "tell it again
/// later" while it is still being handed over, since the runtime may yet fail and the id be let go.
fn copy_of(node: &Node, org: &Id, team: &Id, id: &EnvelopeId) -> Result<Accepted> {
    let is_being_handed = node
        .store()
        .agent_messages_taken(org, team)?
        .iter()
        .any(|record| &record.id == id && !record.is_handed && !record.is_refused);
    if is_being_handed {
        return Err(Error::new(
            ErrorKind::Unavailable,
            "the agent message is being handed to its agent; tell it again later",
        ));
    }
    Ok(Accepted::Duplicate)
}

/// The runtime took it: a copy of the notice is a duplicate from now on, and the copy for the root says it was taken.
async fn mark_handed(node: &Node, message: &MessageFromAgent) -> Result<()> {
    let _guard = node.write_lock().lock().await;
    let records: Vec<TakenRecord> = node
        .store()
        .agent_messages_taken(&message.org, &message.team)?
        .into_iter()
        .map(|record| TakenRecord {
            is_handed: record.is_handed || record.id == message.id,
            ..record
        })
        .collect();
    node.store()
        .save_agent_messages_taken(&message.org, &message.team, &records)?;
    copies::keep_copy(node, message, Some(node.now_text()), None)
}

/// Keeps the record and takes the id, within the addressee's rate. For an id taken already, what its copy is told.
/// The record is written first: a copy of the notice that finds the id taken (it looks without the lock) then always
/// finds the record that says the message is still being handed, never a taken id with no record (`duplicate`).
async fn reserve(node: &Node, message: &MessageFromAgent) -> Result<Option<Result<Accepted>>> {
    let _guard = node.write_lock().lock().await;
    if crate::strict_records::is_message_taken(node, &message.id)? {
        return Ok(Some(copy_of(
            node,
            &message.org,
            &message.team,
            &message.id,
        )));
    }
    let now = node.now();
    // A record of this id with no taken id is one whose id could not be written (a store that failed): it is replaced,
    // never added to, so the id has one record and counts once in the rate.
    let kept: Vec<TakenRecord> = node
        .store()
        .agent_messages_taken(&message.org, &message.team)?
        .into_iter()
        .filter(|record| is_kept(&record.taken_at, now))
        .filter(|record| record.id != message.id)
        .collect();
    let recent = kept
        .iter()
        .filter(|record| record.to == message.to)
        .filter(|record| record.from_team == message.from_team)
        .filter(|record| is_within(&record.taken_at, now, Duration::hours(1)))
        .count();
    if recent >= TAKEN_PER_TEAM_PER_HOUR {
        return Err(Error::new(
            ErrorKind::TooMany,
            format!(
                "{} took {TAKEN_PER_TEAM_PER_HOUR} agent messages from team {} in the last hour",
                message.to, message.from_team
            ),
        ));
    }
    let record = TakenRecord {
        id: message.id.clone(),
        taken_at: node.now_text(),
        from_team: message.from_team.clone(),
        from: message.from.clone(),
        to: message.to.clone(),
        is_refused: false,
        is_handed: false,
        at: Some(message.at.clone()),
        text_sha256: Some(message.text_sha256()),
    };
    node.store().save_agent_messages_taken(
        &message.org,
        &message.team,
        &[kept, vec![record]].concat(),
    )?;
    node.store()
        .record_message_taken(&message.id, &node.now_text())?;
    Ok(None)
}

/// A runtime's 400 or 404 is final: the record says refused. Anything else lets the id go, so that the message can
/// be told again.
async fn settle_refusal(
    node: &Node,
    hosted: &HostedTeam,
    message: &MessageFromAgent,
    refusal: agency_proto::runtime::RuntimeError,
) -> Result<Error> {
    let error = match refusal.status {
        400 => Error::bad_request("the addressee's runtime refused the agent message"),
        404 => Error::not_found(format!(
            "the harness of team {} takes no agent messages",
            hosted.team
        )),
        _ => Error::new(
            ErrorKind::Unavailable,
            "the addressee's runtime cannot take the agent message now",
        ),
    };
    let is_final = matches!(error.kind, ErrorKind::BadRequest | ErrorKind::NotFound);
    let _guard = node.write_lock().lock().await;
    let kept = node
        .store()
        .agent_messages_taken(&message.org, &message.team)?;
    let records: Vec<TakenRecord> = if is_final {
        kept.into_iter()
            .map(|record| TakenRecord {
                is_refused: record.is_refused || record.id == message.id,
                ..record
            })
            .collect()
    } else {
        node.store().forget_message_taken(&message.id)?;
        kept.into_iter()
            .filter(|record| record.id != message.id)
            .collect()
    };
    node.store()
        .save_agent_messages_taken(&message.org, &message.team, &records)?;
    Ok(error)
}
