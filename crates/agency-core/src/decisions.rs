//! Decisions (kind `envelope`). A person's decision is signed with one of their devices; no node signs one.
//! The team's node verifies it before applying it to the team runtime.
use crate::config::HostedTeam;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::outbox::{deliver, enqueue, is_behind_an_answer, numbered, Outcome, Parcel, ParcelBody};
use crate::ports::TakenEnvelope;
use crate::unseen;
use crate::views::{self, is_addressed_to, Reader};
use agency_proto::client::RelayedFor;
use agency_proto::org::SignedOrg;
use agency_proto::refusal::RefusalCode;
use agency_proto::runtime::RuntimeError;
use agency_proto::view::Request;
use agency_proto::Kind;
use agency_proto::{Envelope, EnvelopeId, EnvelopeKind, Id, OrgDefinition, Payload, Signed};
use answering::Answer;
use serde::{Deserialize, Serialize};

mod answering;

/// A decision this node's account made, as kept in the decision log.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionRecord {
    pub id: EnvelopeId,
    pub org: Id,
    pub team: Id,
    pub kind: EnvelopeKind,
    pub target: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relayed_for: Option<RelayedFor>,
    pub payload: Payload,
    pub at: String,
    /// Applied to a team on this node; otherwise sent as an envelope, whose delivery the outbox tracks.
    pub is_local: bool,
    /// The member who decided: the node's own account, or a member it hosts (a guest). Absent in records
    /// made before guests, which were all the node's own account's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Id>,
    /// The device that signed the envelope: its `signer`, which the node had checked against the member's
    /// devices and the signature before it kept the record. Absent in records made before it was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signer: Option<Id>,
    /// The request the decision answered, as this node read it when the decision was made: from the team's runtime
    /// when it applied the decision (a team on this node), or from its last replica of the team when it kept it (a team
    /// on another node). Absent for a priority, a new ticket, a request this node had not read, and records made
    /// before it was kept. Never signed or sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<Request>,
}

impl DecisionRecord {
    /// Whether `account` made this decision, a record without `by` being the node's own account's.
    pub(crate) fn is_by(&self, account: &Id, node_account: &Id) -> bool {
        self.by.as_ref().unwrap_or(node_account) == account
    }
}

/// What people read about a decision once its request is gone: the request's title and the label of the
/// chosen option. Kept in the decision log only; never signed or sent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DecisionNote {
    pub title: Option<String>,
    pub choice_label: Option<String>,
}

impl DecisionRecord {
    /// Whether the record is of this very envelope, so that one sent again is the one that was kept.
    pub(crate) fn is_of(&self, envelope: &Envelope, node_account: &Id) -> bool {
        self.is_by(&envelope.account, node_account)
            && (
                &self.id,
                &self.org,
                &self.team,
                self.kind,
                &self.target,
                &self.payload,
                &self.at,
            ) == (
                &envelope.id,
                &envelope.org,
                &envelope.team,
                envelope.kind,
                &envelope.target,
                &envelope.payload,
                &envelope.at,
            )
    }

    /// The record of a decision whose envelope this node has verified: the signing device is the one the signed
    /// document names, never a value a client sends beside it.
    pub(crate) fn of(signed: &Signed<Envelope>, note: DecisionNote, is_local: bool) -> Self {
        let envelope = &signed.body;
        Self {
            id: envelope.id.clone(),
            org: envelope.org.clone(),
            team: envelope.team.clone(),
            kind: envelope.kind,
            target: envelope.target.clone(),
            title: note.title,
            choice_label: note.choice_label,
            relayed_for: None,
            payload: envelope.payload.clone(),
            at: envelope.at.clone(),
            is_local,
            by: Some(envelope.account.clone()),
            signer: Some(signed.signer.clone()),
            request: None,
        }
    }

    /// The record with what the node learned of the request the decision answered.
    pub(crate) fn with_answered(self, answered: Answered) -> Self {
        Self {
            relayed_for: answered.relayed_for,
            request: answered.request,
            ..self
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Decided {
    /// Applied to a team on this node.
    Applied,
    /// Delivered to the team's node.
    Delivered,
    /// The envelope waits in the outbox, for the reason given: the team's node could not be reached, or an earlier
    /// answer to the same request is still to be delivered.
    Queued(String),
    Refused(String),
}

/// What the node learned of the request an envelope answered while it applied it: whom the decision answered for,
/// and the request as the team's view had it. Both are none for a priority and a new ticket.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Answered {
    pub(crate) relayed_for: Option<RelayedFor>,
    pub(crate) request: Option<Request>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Accepted {
    Applied,
    /// The same envelope arrived before (a retried delivery); it is not applied again.
    Duplicate,
}

/// What a copy of an envelope is told, before anything of it is applied: that it is a duplicate once its effect ended,
/// and to come again while this node, or a command beside it, applies it. One whose end is not known is no copy to
/// refuse: it is handed over again when the runtime does it once for its id, and looked for otherwise (`answering`). A
/// priority that was cut short is refused: the runtime is given no id with it, and would write over what somebody set
/// since.
fn refuse_a_copy(kind: EnvelopeKind, taken: Option<&TakenEnvelope>) -> Result<Option<Accepted>> {
    match taken {
        Some(TakenEnvelope::CutShort { .. }) if kind == EnvelopeKind::Prioritize => {
            Err(cut_short())
        }
        None | Some(TakenEnvelope::CutShort { .. } | TakenEnvelope::Unanswered { .. }) => Ok(None),
        Some(TakenEnvelope::Applied) => Ok(Some(Accepted::Duplicate)),
        Some(TakenEnvelope::InHand) => Err(in_hand()),
    }
}

/// What is said of a decision of which nobody can know whether it took effect.
const CUT_SHORT: &str =
    "It is not known whether this took effect. Check how it stands now before you decide again.";

/// The refusal of a decision of which nobody can know whether it took effect.
pub(crate) fn cut_short() -> Error {
    Error::new(ErrorKind::Conflict, CUT_SHORT).with_code(RefusalCode::EnvelopeCutShort)
}

fn in_hand() -> Error {
    Error::new(
        ErrorKind::Unavailable,
        "the decision is being applied; send it again later",
    )
}

/// As a node starts to answer requests: what was being applied when it stopped is cut short, and nobody can know how it
/// ended. A record that cannot be read or written keeps its marks, and a copy is told to come again.
pub(crate) fn find_cut_short(node: &Node) {
    let is_in_hand =
        |id: &str| EnvelopeId::try_from(id.to_owned()).is_ok_and(|id| node.in_hand().holds(&id));
    if let Err(error) = node.store().cut_short_applying(&is_in_hand) {
        let line = format!("which decisions were cut short could not be found: {error}");
        node.journal().warn("decisions", &line);
    }
}

/// Runs `effect` once the envelope's id is recorded with a mark that it is being applied, so that a stop, or a write that
/// fails, after the runtime took the decision cannot let a copy be applied as a first one. An effect that fails lets the id
/// go, so that a copy is taken as a first one: it applied nothing here, and the refusal it gets is the runtime's again. One
/// that may have acted all the same (`may_have_acted`) leaves the mark that it is unanswered, and from then on no later
/// refusal says that it applied nothing: it is cut short. A record that cannot be written is a failure before the effect,
/// and nothing is handed over. The caller holds the write lock, and runs this to its end.
async fn recorded_first<T>(
    node: &Node,
    signed: &Signed<Envelope>,
    effect: impl std::future::Future<Output = Result<T>>,
) -> Result<T> {
    let id = &signed.body.id;
    let _held = node.in_hand().take(id).ok_or_else(in_hand)?;
    let is_repeat = matches!(
        crate::strict_records::envelope_taken(node, id)?,
        Some(TakenEnvelope::CutShort { .. } | TakenEnvelope::Unanswered { .. })
    );
    node.store()
        .record_applying(id, &signed.digest(), &node.now_text())
        .map_err(|_| {
            Error::new(
                ErrorKind::Unavailable,
                "this node could not record the decision now; send it again",
            )
        })?;
    let result = effect.await;
    // A mark that cannot be taken away, and an id that cannot be let go, stay: no copy is applied.
    let store = node.store();
    let settled = match &result {
        Ok(_) => store.settle_applying(id),
        Err(error) if is_refusal(error) && is_repeat => store.cut_short(id),
        Err(error) if is_repeat || may_have_acted(error) => store.leave_unanswered(id),
        Err(_) => store.forget_applied(id),
    };
    note_unsettled(node, settled);
    result.map_err(|error| match is_repeat && is_refusal(&error) {
        true => cut_short(),
        false => error,
    })
}

/// Says in the journal that how a decision ended could not be written down.
fn note_unsettled(node: &Node, settled: Result<()>) {
    if let Err(error) = settled {
        let line = format!("how a decision ended could not be written down: {error}");
        node.journal().warn("decisions", &line);
    }
}

/// Whether an effect that failed is not to be tried again.
fn is_refusal(error: &Error) -> bool {
    !matches!(error.kind, ErrorKind::Unavailable | ErrorKind::Internal)
}

/// Whether the runtime was given the decision and may have done it, though no answer says so.
fn may_have_acted(error: &Error) -> bool {
    let said = RuntimeError {
        status: 503,
        message: error.message.clone(),
    };
    error.kind == ErrorKind::Unavailable && said.may_have_acted()
}

/// A runtime's 400 and 404 are refusals; everything else means the runtime cannot act now.
pub(crate) fn runtime_refusal(error: RuntimeError) -> Error {
    let kind = match error.status {
        400 => ErrorKind::BadRequest,
        404 => ErrorKind::NotFound,
        _ => ErrorKind::Unavailable,
    };
    Error::new(kind, error.message)
}

/// Why a decision queued behind another answer to its request was not tried.
const WAITS_FOR_AN_ANSWER: &str = "an earlier answer to the same request is still to be delivered";

/// Queues a signed envelope for the team's node, logs it, and tries to deliver it now, unless an earlier answer to its
/// request is still to be delivered: it then goes after that one, with the outbox.
pub(crate) async fn send_envelope(
    node: &Node,
    to: String,
    signed: Signed<Envelope>,
    record: DecisionRecord,
) -> Result<Decided> {
    let parcel = Parcel::new(to, ParcelBody::Envelope(Box::new(signed)), &node.now_text());
    let parcel = {
        let _intake = node.intake();
        let parcel = numbered(node, parcel)?;
        enqueue(node, &parcel)?;
        parcel
    };
    node.store().append_decision(&record)?;
    if is_behind_an_answer(node, &parcel)? {
        return Ok(Decided::Queued(WAITS_FOR_AN_ANSWER.to_owned()));
    }
    Ok(match deliver(node, &parcel).await? {
        Outcome::Delivered => Decided::Delivered,
        Outcome::Unreachable(message) => {
            Decided::Queued(format!("the team's node is unreachable: {message}"))
        }
        Outcome::Refused(refused) => Decided::Refused(refused.message),
    })
}

/// Only the request's addressee decides it, by the rule that also gives each reader their requests
/// (`views::is_addressed_to`, the same rule as `mine`): the member the request's `to` names in the
/// hosted team's `people`, or the team's owner when `to` is absent or unmapped. The request is the one
/// whose `answerWith` is the envelope's kind and target, in the team's view now. A request that is not
/// waiting and a request addressed to someone else get the same refusal, so an answerer, who reads only
/// their own requests, cannot learn of others' from it.
///
/// It gives the request as the view has it, and the seat or external party the request is addressed to, with its
/// label as `definition` has it, when the decider answers for it.
async fn check_addressee(
    node: &Node,
    hosted: &HostedTeam,
    definition: &OrgDefinition,
    envelope: &Envelope,
    person: &Id,
) -> Result<Answered> {
    let view = views::runtime_view(node, hosted).await?;
    let reader = Reader::Hosted {
        hosted,
        person,
        definition,
    };
    let found = view.requests.iter().find(|request| {
        request.answer_with.kind == envelope.kind
            && request.answer_with.target == envelope.target
            && is_addressed_to(&reader, request)
    });
    match found {
        Some(request) => {
            check_choice_is_offered(request, envelope)?;
            Ok(Answered {
                relayed_for: relayed_for(definition, hosted, request.to.as_deref()),
                request: Some(request.clone()),
            })
        }
        None => Err(Error::new(
            ErrorKind::Forbidden,
            format!(
                "no request {} waits for a decision from {person}",
                envelope.target
            ),
        )),
    }
}

/// The seat or external party a request `to` is addressed to, with its label as `definition` has it.
fn relayed_for(
    definition: &OrgDefinition,
    hosted: &HostedTeam,
    to: Option<&str>,
) -> Option<RelayedFor> {
    views::addressed_party(definition, hosted, to).map(|(id, label)| RelayedFor {
        id: id.clone(),
        label: label.to_owned(),
    })
}

/// A choice in the answer is one of the request's options, from the view just read: the runtime is never handed a
/// choice that a request which lists options does not offer. A request that lists none takes its answer as text, and is
/// left to the runtime as before.
fn check_choice_is_offered(
    request: &agency_proto::view::Request,
    envelope: &Envelope,
) -> Result<()> {
    let Some(choice) = &envelope.payload.choice else {
        return Ok(());
    };
    if request.options.is_empty() || request.options.iter().any(|option| &option.key == choice) {
        return Ok(());
    }
    Err(Error::bad_request("the request does not offer this choice"))
}

/// Verifies an envelope sent to a team on this node and applies it. Checked in order: shape, where it
/// was sent, membership and signature, expiry, replay, for an answer with text the custody of the signing
/// device (`answer_custody`), and that the decider is the request's addressee.
/// An unknown org or team, a non-member, an unknown device, and a wrong signature are all refused like
/// an unknown team (see `unseen`).
pub async fn accept_envelope(
    node: &Node,
    org: &Id,
    team: &Id,
    signed: Signed<Envelope>,
) -> Result<Accepted> {
    Ok(
        accept_envelope_for(node, org, team, signed, unseen::Asker::Federation)
            .await?
            .0,
    )
}

/// `accept_envelope`, and what the node learned of the request it answered (`Answered`).
/// `accept_envelope`, for `asker`: from another node a stored definition this node cannot read is an org it does not
/// have (agency#5055); the owner's own paths keep the error that says why.
pub(crate) async fn accept_envelope_for(
    node: &Node,
    org: &Id,
    team: &Id,
    signed: Signed<Envelope>,
    asker: unseen::Asker,
) -> Result<(Accepted, Answered)> {
    match verify_and_apply(node, org, team, &signed, asker).await {
        Err(error) if is_refusal(&error) => after_a_refusal(node, &signed, error).await,
        other => other,
    }
}

/// What a document that is refused now is told when this node took this very one before: the same body under the same
/// signature, which passed every check then. A person who left, a device taken away, a team that moved or a time that ran
/// out since says nothing of what became of the first copy, and its sender has to know that. Only who holds the signed
/// document is told, and only how that one ended; one that differs in anything gets its refusal. A record that cannot be
/// read says nothing.
async fn after_a_refusal(
    node: &Node,
    signed: &Signed<Envelope>,
    error: Error,
) -> Result<(Accepted, Answered)> {
    // That one was found out just now, with a look in the view where one is made.
    if error.code == Some(RefusalCode::EnvelopeCutShort) {
        return Err(error);
    }
    let digest = signed.digest();
    let taken = || node.store().document_taken(&signed.body.id, &digest);
    // Who applies it holds the write lock until its end, so a copy is told to come again without waiting for it.
    match taken().ok().flatten() {
        None => return Err(error),
        Some(TakenEnvelope::InHand) => return Err(in_hand()),
        Some(_) => {}
    }
    let _guard = node.write_lock().lock().await;
    match taken().ok().flatten() {
        None => Err(error),
        Some(TakenEnvelope::Applied) => Ok((Accepted::Duplicate, Answered::default())),
        Some(TakenEnvelope::InHand) => Err(in_hand()),
        Some(TakenEnvelope::CutShort { since } | TakenEnvelope::Unanswered { since }) => {
            let found = answering::found(node, signed, &since).await?;
            let Some(answered) = found else {
                note_unsettled(node, node.store().cut_short(&signed.body.id));
                return Err(cut_short());
            };
            Ok((Accepted::Applied, answered))
        }
    }
}

async fn verify_and_apply(
    node: &Node,
    org: &Id,
    team: &Id,
    signed: &Signed<Envelope>,
    asker: unseen::Asker,
) -> Result<(Accepted, Answered)> {
    let envelope = &signed.body;
    envelope.validate().map_err(Error::bad_request)?;
    if &envelope.org != org || &envelope.team != team {
        return Err(Error::bad_request(
            "the envelope's org and team differ from where it was sent",
        )
        .with_code(RefusalCode::EnvelopeElsewhere));
    }
    let hosted = node.hosted(org, team);
    let doc = unseen::definition_for(node, org, asker)?;
    let definition = doc.as_ref().map(|doc| &doc.body);
    let found =
        definition.and_then(|definition| definition.device(&envelope.account, &signed.signer));
    let is_valid = unseen::check(
        signed,
        Kind::Envelope,
        found.map(|(_, device)| &device.public_key),
    );
    let (account, signer) = (&envelope.account, &signed.signer);
    let (person, custody) = match (definition, found) {
        (None, _) => {
            return Err(unseen::refused(format!(
                "an envelope from {account} for {org}, an org this node does not have"
            )))
        }
        (Some(definition), None) if definition.member(account).is_none() => {
            return Err(unseen::refused(format!(
                "an envelope from {account}, who is not a member of {org}"
            )))
        }
        (Some(_), None) => {
            return Err(unseen::refused(format!(
                "an envelope from {account} signed as {signer}, which is not one of their devices"
            )))
        }
        (Some(_), Some(_)) if !is_valid => {
            return Err(unseen::refused(format!(
                "an envelope from {account} whose signature does not match device {signer}"
            )))
        }
        (Some(_), Some((person, device))) => (person, device.custody()),
    };
    // A team that moved away is not served here any more: its refusal names where it went, before the one for a team
    // that never ran here.
    crate::team_moves::refuse_if_moved_away(node, org, team)?;
    let Some(hosted) = hosted else {
        return Err(unseen::refused_member(format!(
            "an envelope from {account} for {org}/{team}, which does not run on this node"
        )));
    };
    if !envelope.is_fresh(node.now()) {
        return Err(
            Error::bad_request("the envelope expired, or its time is too far ahead")
                .with_code(RefusalCode::EnvelopeExpired),
        );
    }
    if is_from_before_the_team_came(node, doc.as_deref(), envelope)? {
        return Err(
            Error::bad_request("the envelope was made before the team came to this node")
                .with_code(RefusalCode::EnvelopeBeforeTeamHere),
        );
    }
    // A copy of what is in hand is told so at once: the lock is held until the runtime has answered.
    if node.in_hand().holds(&envelope.id) {
        return Err(in_hand());
    }
    let _guard = node.write_lock().lock().await;
    let taken = crate::strict_records::envelope_taken(node, &envelope.id)?;
    if let Some(copy) = refuse_a_copy(envelope.kind, taken.as_ref())? {
        return Ok((copy, Answered::default()));
    }
    if !envelope.kind.answers_a_request() {
        recorded_first(node, signed, async {
            match envelope.kind {
                EnvelopeKind::Prioritize => {
                    crate::priorities::apply(node, &hosted, envelope, &person.id).await
                }
                EnvelopeKind::CreateTicket => {
                    crate::ticket_creation::apply(node, &hosted, envelope, &person.id).await
                }
                _ => crate::task_changes::apply(node, &hosted, envelope, &person.id).await,
            }
        })
        .await?;
        crate::applied_decisions::note_applied(node, signed, &person.id, None, None);
        return Ok((Accepted::Applied, Answered::default()));
    }
    let definition = definition.ok_or_else(|| Error::internal("the org's definition is gone"))?;
    let answer = Answer {
        hosted: &hosted,
        definition,
        signed,
        person: &person.id,
    };
    let answered = answering::apply(node, &answer, custody, taken).await?;
    Ok((Accepted::Applied, answered))
}

/// Whether `envelope` was made before its team was placed on the node it runs on now: it was made for the node the
/// team ran on before, which received it, and which this node cannot know applied it.
/// A version of the org's history that this node kept and cannot read decides nothing: the envelope is sent again.
fn is_from_before_the_team_came(
    node: &Node,
    doc: Option<&SignedOrg>,
    envelope: &Envelope,
) -> Result<bool> {
    let placed = match doc {
        Some(doc) => {
            crate::team_moves::placed_at(node, doc, &envelope.team, node.now()).map_err(|_| {
                Error::new(
                    ErrorKind::Unavailable,
                    "this node could not read the history of the org just now; send it again",
                )
            })?
        }
        None => None,
    };
    let made = agency_proto::clock::parse(&envelope.at);
    Ok(matches!((made, placed), (Some(made), Some(placed)) if made < placed))
}
