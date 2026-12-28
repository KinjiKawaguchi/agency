//! Decisions signed by one of the account's devices: by a client (the Client API relays them) or by the
//! CLI device. The home node checks each one as the team's node will, then applies or sends it. It never
//! signs them itself.
use crate::decisions::{
    accept_envelope_for, send_envelope, Accepted, Answered, Decided, DecisionNote, DecisionRecord,
};
use crate::devices::DeviceSigner;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs;
use crate::peer_features::refusal_for_lacking;
use crate::views::{is_addressed_to, remote_addressed_party, Reader};
use agency_proto::about::Capability;
use agency_proto::client::RelayedFor;
use agency_proto::device::{envelope_key, envelope_signer};
use agency_proto::org::{SignedOrg, TeamPlace};
use agency_proto::refusal::RefusalCode;
use agency_proto::{Envelope, EnvelopeId, EnvelopeKind, Id, Kind, OrgDefinition, Payload, Signed};

/// What a decision signed by one of this node's account's devices must be before the node keeps it: its
/// own account's, for the team it was sent to, well formed, fresh, and signed by one of the account's
/// devices in an org the node has. It gives the org's definition and where the org places the team.
pub(crate) fn check_signed(
    node: &Node,
    account: &Id,
    org: &Id,
    team: &Id,
    signed: &Signed<Envelope>,
) -> Result<(SignedOrg, TeamPlace)> {
    let envelope = &signed.body;
    // The account the caller acts as: the node's own, or the hosted member a guest is.
    if &envelope.account != account {
        return Err(Error::new(
            ErrorKind::Forbidden,
            "this node relays only the decisions of the account the caller acts as",
        ));
    }
    if &envelope.org != org || &envelope.team != team {
        return Err(Error::bad_request(
            "the envelope's org and team differ from where it was sent",
        )
        .with_code(RefusalCode::EnvelopeElsewhere));
    }
    envelope.validate().map_err(Error::bad_request)?;
    if !envelope.is_fresh(node.now()) {
        return Err(
            Error::bad_request("the envelope expired, or its time is too far ahead")
                .with_code(RefusalCode::EnvelopeExpired),
        );
    }
    let doc = orgs::load(node, org).map_err(|_| Error::not_found("not found"))?;
    envelope_signer(&doc.body, signed).map_err(|why| {
        // Which of the two it is, for a client: a device the definition does not list, or a signature that does not
        // verify with the key of one it does.
        let code = match envelope_key(&doc.body, signed) {
            Some(_) => RefusalCode::SignatureDoesNotMatch,
            None => RefusalCode::DeviceNotListed,
        };
        Error::unauthorized(why, code)
    })?;
    let place = doc
        .body
        .team(team)
        .ok_or_else(|| Error::not_found("not found"))?
        .clone();
    refuse_for_lacking_node(node, org, team, &place, envelope.kind)?;
    Ok((doc, place))
}

/// A `prioritize`, a `createTicket`, a `setStatus` or an `assign` for a team on another node that this node has read recently and found
/// without the capability of its kind is refused here, with the release the node runs, instead of being queued for
/// a node that would refuse it. A node never read, or not read lately, says nothing, and the envelope is sent.
fn refuse_for_lacking_node(
    node: &Node,
    org: &Id,
    team: &Id,
    place: &TeamPlace,
    kind: EnvelopeKind,
) -> Result<()> {
    let (capability, what) = match kind {
        EnvelopeKind::Prioritize => (Capability::Prioritize, "a ticket's priority being set"),
        EnvelopeKind::CreateTicket => (Capability::CreateTicket, "a ticket being created"),
        EnvelopeKind::SetStatus => (Capability::SetStatus, "a task's status being set"),
        EnvelopeKind::Assign => (Capability::Assign, "a task being given to someone"),
        EnvelopeKind::Answer | EnvelopeKind::Judge => return Ok(()),
    };
    if node.runs_here(org, team) {
        return Ok(());
    }
    match refusal_for_lacking(node, org, &place.node, capability, what) {
        Some(reason) => Err(Error::bad_request(reason)),
        None => Ok(()),
    }
}

/// Relays a decision signed by one of this node's account's devices to its team, and waits for the answer:
/// the CLI's way. A client's decision is kept and answered at once instead (`kept::keep_signed`).
pub async fn decide_signed(
    node: &Node,
    account: &Id,
    org: &Id,
    team: &Id,
    signed: Signed<Envelope>,
    note: DecisionNote,
) -> Result<Decided> {
    let (doc, place) = check_signed(node, account, org, team, &signed)?;
    let envelope = &signed.body;
    crate::strict_records::decision_log_is_readable(node)?;
    let is_local = node.runs_here(org, team);
    let record = DecisionRecord::of(&signed, note, is_local);
    if !is_local {
        // The replica is read as the node's own account's: for anyone else it says nothing of them.
        let answered = if account == &node.account() {
            remote_answered(node, &doc.body, org, team, envelope)?
        } else {
            Answered::default()
        };
        let record = record.with_answered(answered);
        return send_envelope(node, place.node, signed, record).await;
    }
    let (accepted, answered) =
        accept_envelope_for(node, org, team, signed, crate::unseen::Asker::Owner).await?;
    if accepted == Accepted::Applied {
        let record = record.with_answered(answered);
        node.store().append_decision(&record)?;
    }
    Ok(Decided::Applied)
}

/// What a decision for a team on another node answered, as this node's last replica of the team and its definition of
/// the org have it: the request it answers, and the seat or external party that request is addressed to, when the
/// team's node said the signer answers for it. The team's node decides whether to accept the decision; this is only
/// what the decision log says it was made for.
pub(crate) fn remote_answered(
    node: &Node,
    definition: &OrgDefinition,
    org: &Id,
    team: &Id,
    envelope: &Envelope,
) -> Result<Answered> {
    let Some(replica) = node.store().load_replica(org, team)? else {
        return Ok(Answered::default());
    };
    Ok(answered_in(&replica, definition, envelope))
}

fn answered_in(
    replica: &crate::views::Replica,
    definition: &OrgDefinition,
    envelope: &Envelope,
) -> Answered {
    let reader = Reader::of_replica(replica);
    let Some(request) = replica.view.as_ref().and_then(|view| {
        view.requests.iter().find(|request| {
            request.answer_with.kind == envelope.kind
                && request.answer_with.target == envelope.target
                && is_addressed_to(&reader, request)
        })
    }) else {
        return Answered::default();
    };
    let relayed_for = remote_addressed_party(
        definition,
        &replica.answers_for,
        &envelope.account,
        request.to.as_deref(),
    )
    .map(|(id, label)| RelayedFor {
        id: id.clone(),
        label: label.to_owned(),
    });
    Answered {
        relayed_for,
        request: Some(request.clone()),
    }
}

/// Decides with the CLI device: builds the envelope, signs it with the device key, and relays it.
pub async fn decide_with_device(
    node: &Node,
    device: DeviceSigner<'_>,
    org: &Id,
    team: &Id,
    kind: EnvelopeKind,
    target: String,
    payload: Payload,
) -> Result<Decided> {
    let envelope = Envelope {
        id: EnvelopeId::from_bytes(node.random()),
        kind,
        org: org.clone(),
        team: team.clone(),
        target,
        payload,
        account: node.account(),
        at: node.now_text(),
    };
    envelope.validate().map_err(Error::bad_request)?;
    let signed = Signed::sign(Kind::Envelope, envelope, device.id.clone(), device.key)
        .map_err(|error| Error::internal(error.to_string()))?;
    let account = node.account();
    let target = signed.body.target.clone();
    let decided = decide_signed(node, &account, org, team, signed, DecisionNote::default()).await?;
    crate::holds::answered(
        node,
        &crate::guests::Caller::Owner,
        org,
        team,
        kind,
        &target,
    );
    Ok(decided)
}
