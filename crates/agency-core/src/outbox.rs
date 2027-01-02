//! The outbox. Everything sent to another node (decision envelopes, new org versions, and device changes) is queued here
//! first and removed once delivered. Unreachable nodes are retried with backoff; a parcel refused with a
//! 4xx (other than 408 and 429) is not retried and moves to the refused box. A decision for a team on this
//! node waits here too, until a background task applies it to the team's runtime (see `kept`).
mod order;

pub(crate) use order::{is_behind_an_answer, numbered};

use crate::conversations::MessageState;
use crate::error::Result;
use crate::kept::apply_here;
use crate::node::Node;
use crate::ports::{PeerError, TakenEnvelope};
use crate::routes;
use agency_proto::client::home_node_origin;
use agency_proto::clock::{self, Duration};
use agency_proto::digest::sha256_hex;
use agency_proto::org::SignedOrg;
use agency_proto::refusal::RefusalCode;
use agency_proto::runtime::RuntimeError;
use agency_proto::{DeviceChange, Envelope, Signed};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", content = "doc", rename_all = "lowercase")]
pub enum ParcelBody {
    Envelope(Box<Signed<Envelope>>),
    Org(Box<SignedOrg>),
    /// For the org's root node.
    Device(Box<Signed<DeviceChange>>),
    /// A member's message to an agent, for the team's node (or this node's own runtime).
    Message(Box<Signed<agency_proto::Message>>),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Parcel {
    pub id: String,
    /// The receiving node's origin.
    pub to: String,
    pub body: ParcelBody,
    pub queued_at: String,
    pub attempts: u32,
    pub next_at: String,
    pub last_error: Option<String>,
    /// The reason of a refusal, when a client says it in words of its own (`Refused::code`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_code: Option<String>,
    /// For a decision, the number it got when the node kept it: greater than that of every parcel then waiting. 0 for
    /// the other parcels, and for one kept by a release that numbered none.
    #[serde(default)]
    pub order: u64,
    /// For a decision: a try was handed over, and how it ended is not known. Written before each try, so that a stop in
    /// the middle leaves it, and taken back only after a try that cannot have acted.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_handed_over: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Delivered,
    Refused(Refused),
    Unreachable(String),
}

/// Why a parcel was refused for good: the receiver's sentence, and its code when a client has words of its own for it
/// that hold for a decision wherever it was sent.
#[derive(Debug, PartialEq, Eq)]
pub struct Refused {
    pub message: String,
    pub code: Option<RefusalCode>,
}

impl Refused {
    pub(crate) fn new(message: String, code: Option<RefusalCode>) -> Self {
        Self {
            message,
            code: code.filter(|code| *code == RefusalCode::EnvelopeCutShort),
        }
    }
}

impl From<String> for Refused {
    fn from(message: String) -> Self {
        Self::new(message, None)
    }
}

impl From<&str> for Refused {
    fn from(message: &str) -> Self {
        Self::from(message.to_owned())
    }
}

/// Waits before the 1st, 2nd, ... retry; the last one repeats.
pub const BACKOFF_SECONDS: [i64; 5] = [15, 30, 60, 120, 300];

/// Waits before the 1st, 2nd, ... retry of a decision for a team on this node, whose runtime has to be
/// reached by this node itself. Shorter than `BACKOFF_SECONDS`: nothing else can be down.
pub const LOCAL_BACKOFF_SECONDS: [i64; 6] = [2, 5, 15, 30, 60, 120];

/// A decision for a team on this node is tried this many times; after the last the parcel is refused, so
/// that a runtime that stays down does not keep a decision waiting for ever.
pub const LOCAL_TRIES: u32 = LOCAL_BACKOFF_SECONDS.len() as u32 + 1;

impl Parcel {
    /// An envelope keeps its id. An org version gets an id from its receiver, org, and version, so
    /// queuing the same version twice for the same node keeps one parcel.
    pub fn new(to: String, body: ParcelBody, now: &str) -> Self {
        let id = match &body {
            ParcelBody::Envelope(signed) => signed.body.id.as_str().to_owned(),
            ParcelBody::Org(doc) => {
                sha256_hex(format!("{to}\n{}\n{}", doc.body.org, doc.body.version).as_bytes())[..32]
                    .to_owned()
            }
            ParcelBody::Device(change) => sha256_hex(change.signature.as_bytes())[..32].to_owned(),
            ParcelBody::Message(signed) => signed.body.id.as_str().to_owned(),
        };
        Self {
            id,
            to,
            body,
            queued_at: now.to_owned(),
            attempts: 0,
            next_at: now.to_owned(),
            last_error: None,
            last_code: None,
            order: 0,
            is_handed_over: false,
        }
    }
}

pub fn enqueue(node: &Node, parcel: &Parcel) -> Result<()> {
    node.store().put_parcel(parcel)
}

pub fn pending(node: &Node) -> Result<Vec<Parcel>> {
    node.store().pending_parcels()
}

/// 408, 429, and 5xx mean "try again later"; every other status is a refusal.
pub fn is_retryable(status: u16) -> bool {
    status == 408 || status == 429 || (500..600).contains(&status)
}

/// Whether the parcel is a decision for a team this node runs, which the node applies itself.
fn is_applied_here(node: &Node, parcel: &Parcel) -> bool {
    match &parcel.body {
        ParcelBody::Envelope(signed) => node.runs_here(&signed.body.org, &signed.body.team),
        ParcelBody::Message(signed) => node.runs_here(&signed.body.org, &signed.body.team),
        ParcelBody::Org(_) | ParcelBody::Device(_) => false,
    }
}

/// How one try ended, and whether the receiver may have acted on it though no answer says so.
struct Tried {
    outcome: Outcome,
    may_have_acted: bool,
}

impl Tried {
    /// A try for a team on this node: the runtime's failure is in the words of the outcome.
    fn here(outcome: Outcome) -> Self {
        let may_have_acted = match &outcome {
            Outcome::Unreachable(message) => RuntimeError {
                status: 503,
                message: message.clone(),
            }
            .may_have_acted(),
            Outcome::Delivered | Outcome::Refused(_) => false,
        };
        Self {
            outcome,
            may_have_acted,
        }
    }
}

async fn send(node: &Node, parcel: &Parcel) -> Tried {
    match &parcel.body {
        ParcelBody::Envelope(signed) if is_applied_here(node, parcel) => {
            return Tried::here(apply_here(node, signed).await);
        }
        ParcelBody::Message(signed) if is_applied_here(node, parcel) => {
            return Tried::here(crate::conversations::apply_here(node, signed).await);
        }
        _ => {}
    }
    let sent = post(node, parcel).await;
    let may_have_acted = sent.as_ref().is_err_and(PeerError::may_have_acted);
    // The receiver keeps no id for longer than that, and a refusal that no node wrote is no answer of the receiver's:
    // neither says that no try was applied.
    let is_too_old = matches!(&sent, Err(PeerError::Status { code, .. }) if *code == Some(RefusalCode::EnvelopeExpired));
    let is_without_words = sent.as_ref().is_err_and(PeerError::is_without_words);
    let outcome = match (&parcel.body, outcome_of(sent)) {
        // The team's node is another machine: its refusal is kept and shown in this node's own words only.
        (ParcelBody::Message(_), Outcome::Refused(said)) => {
            Outcome::Refused(crate::conversations::refusal::in_own_words(&said.message).into())
        }
        (_, Outcome::Refused(_)) if (is_too_old || is_without_words) && parcel.is_handed_over => {
            not_known()
        }
        (_, outcome) => outcome,
    };
    Tried {
        outcome,
        may_have_acted,
    }
}

/// Notes that a decision is handed over, before its try: this node may stop before it knows how the try ended.
fn note_handed_over(node: &Node, parcel: &Parcel) -> Result<()> {
    if parcel.is_handed_over || !matches!(parcel.body, ParcelBody::Envelope(_)) {
        return Ok(());
    }
    node.store().put_parcel(&Parcel {
        is_handed_over: true,
        ..parcel.clone()
    })
}

/// Sends the parcel to the node it is for.
async fn post(node: &Node, parcel: &Parcel) -> Result<(), PeerError> {
    let (peers, to) = (node.peers(), &parcel.to);
    match &parcel.body {
        ParcelBody::Envelope(signed) => {
            let path = routes::envelopes(&signed.body.org, &signed.body.team);
            peers.post_envelope(to, &path, signed).await
        }
        ParcelBody::Org(doc) => {
            let path = routes::definition(&doc.body.org);
            peers.post_definition(to, &path, doc).await
        }
        ParcelBody::Device(change) => {
            let path = routes::devices(&change.body.org);
            peers
                .post_device_change(to, &path, change)
                .await
                .map(|_| ())
        }
        ParcelBody::Message(signed) => {
            let path = routes::messages(&signed.body.org, &signed.body.team);
            peers.post_message(to, &path, signed).await
        }
    }
}

pub(crate) fn outcome_of<T>(sent: Result<T, PeerError>) -> Outcome {
    match sent {
        Ok(_) => Outcome::Delivered,
        Err(PeerError::Status {
            status,
            message,
            code,
        }) if !is_retryable(status) => Outcome::Refused(Refused::new(message, code)),
        Err(error) => Outcome::Unreachable(error.to_string()),
    }
}

/// Delivers one parcel, then removes it, moves it to the refused box, or schedules its next attempt.
pub async fn deliver(node: &Node, parcel: &Parcel) -> Result<Outcome> {
    note_handed_over(node, parcel)?;
    let tried = send(node, parcel).await;
    let is_decision = matches!(parcel.body, ParcelBody::Envelope(_));
    let parcel = &Parcel {
        is_handed_over: parcel.is_handed_over || (is_decision && tried.may_have_acted),
        ..parcel.clone()
    };
    let outcome = known_end(node, parcel, bounded(node, parcel, tried.outcome));
    if let Outcome::Refused(refused) = &outcome {
        let reason = Some(refused.message.clone());
        tell_here(node, parcel, MessageState::Refused, reason).await;
    }
    settle(node, parcel, &outcome)?;
    Ok(outcome)
}

/// Says in the conversation of a team on this node that a message of its parcel goes no further, before the parcel is let
/// go: a stop between the two leaves a message that is ended again, never one of which nobody is told. The end stands
/// whether or not it could be written down.
async fn tell_here(node: &Node, parcel: &Parcel, state: MessageState, reason: Option<String>) {
    if let (ParcelBody::Message(signed), true) = (&parcel.body, is_applied_here(node, parcel)) {
        let _ = crate::conversations::refused_here(node, &signed.body, state, reason).await;
    }
}

/// How a decision for a team on this node ends that the outbox lets go: whatever its last try said, one that was applied
/// was delivered, and of one that was cut short nobody can know it. Nor can they of one that still has the mark of being
/// applied: it may be in another process's hands, or that process ended.
fn known_end(node: &Node, parcel: &Parcel, outcome: Outcome) -> Outcome {
    let (ParcelBody::Envelope(signed), Outcome::Refused(_), true) =
        (&parcel.body, &outcome, is_applied_here(node, parcel))
    else {
        return outcome;
    };
    match crate::strict_records::envelope_taken(node, &signed.body.id) {
        Ok(Some(TakenEnvelope::Applied)) => Outcome::Delivered,
        Ok(Some(TakenEnvelope::CutShort | TakenEnvelope::InHand)) => not_known(),
        _ => outcome,
    }
}

/// The end of a decision of which nobody can know whether it took effect.
fn not_known() -> Outcome {
    let error = crate::decisions::cut_short();
    Outcome::Refused(Refused::new(error.message, error.code))
}

/// How a parcel ends whose time is over. That it expired is said only when no try can have acted.
fn expiry(node: &Node, parcel: &Parcel) -> Outcome {
    let end = match parcel.is_handed_over {
        true => not_known(),
        false => Outcome::Refused(EXPIRED_REASON.into()),
    };
    known_end(node, parcel, end)
}

/// An attempt that failed for the last time that a decision for a team on this node is tried is a refusal. That the
/// runtime did not take it is said only when no try can have acted.
fn bounded(node: &Node, parcel: &Parcel, outcome: Outcome) -> Outcome {
    match outcome {
        Outcome::Unreachable(why)
            if is_applied_here(node, parcel) && parcel.attempts + 1 >= LOCAL_TRIES =>
        {
            if parcel.is_handed_over {
                return not_known();
            }
            let message =
                format!("the team's runtime did not take it after {LOCAL_TRIES} tries: {why}");
            Outcome::Refused(message.into())
        }
        other => other,
    }
}

/// After an attempt: removes a delivered parcel, moves a refused one to the refused box, or schedules
/// the next attempt.
pub(crate) fn settle(node: &Node, parcel: &Parcel, outcome: &Outcome) -> Result<()> {
    // A node that answered, even to refuse, is there: the replicas of its teams that wait for it are read at the next pass.
    if !matches!(outcome, Outcome::Unreachable(_)) {
        node.note_answer(&parcel.to);
    }
    match outcome {
        Outcome::Delivered => node.store().remove_parcel(&parcel.id)?,
        Outcome::Refused(refused) => {
            node.store().refuse_parcel(&Parcel {
                last_error: Some(refused.message.clone()),
                last_code: refused.code.map(|code| code.as_str().to_owned()),
                ..parcel.clone()
            })?;
            node.store().remove_parcel(&parcel.id)?;
        }
        Outcome::Unreachable(message) => {
            let schedule: &[i64] = if is_applied_here(node, parcel) {
                &LOCAL_BACKOFF_SECONDS
            } else {
                &BACKOFF_SECONDS
            };
            let wait = schedule[(parcel.attempts as usize).min(schedule.len() - 1)];
            let next_at = clock::format(node.now() + Duration::seconds(wait));
            node.store().put_parcel(&Parcel {
                attempts: parcel.attempts + 1,
                next_at,
                last_error: Some(message.clone()),
                ..parcel.clone()
            })?;
        }
    }
    crate::conversations::settled(node, parcel, outcome)?;
    Ok(())
}

/// How many days a refused parcel is kept for people to read (the decision log and the desk show it as refused), counted
/// from the day it was refused. After that the node deletes it: it holds the text of a decision.
pub const REFUSED_KEEP_DAYS: u32 = 30;

/// Deletes the refused parcels that have been kept `REFUSED_KEEP_DAYS` days.
pub fn prune_refused_parcels(node: &Node) -> Result<()> {
    node.store()
        .prune_refused(REFUSED_KEEP_DAYS, &node.now_text())
}

/// Why an envelope that stayed in the outbox past its acceptance period is refused.
pub const EXPIRED_REASON: &str = "expired before it was delivered";

/// Whether a parcel can no longer be of use, and so is not retried any more. An envelope more than 7 days old
/// is refused by every node, so it moves to the refused box with `EXPIRED_REASON` (the decision log and the desk
/// show it as refused, as for any refusal), or as one of which nobody can know it when a try may have acted (`expiry`). A version of an org is of no use to a node that the org's latest version
/// places no team on, once a newer version is waiting for that node: the node left the org, and nothing is queued
/// for it after the version that removed it, so that version is the newest that is waiting, and it stays however many
/// versions the root signs after it (it is what tells the node it was removed). Only the older ones are dropped.
enum Stale {
    Expired,
    Superseded,
}

/// The newest version of each org that is waiting for the node the parcels are for.
fn newest_waiting(parcels: &[Parcel]) -> std::collections::BTreeMap<agency_proto::Id, u64> {
    let mut newest = std::collections::BTreeMap::new();
    for parcel in parcels {
        if let ParcelBody::Org(doc) = &parcel.body {
            let version = newest.entry(doc.body.org.clone()).or_insert(0);
            *version = (*version).max(doc.body.version);
        }
    }
    newest
}

/// Whether two origins name the same node, written however each was: as a client compares a home node's.
fn is_same_node(one: &str, other: &str) -> bool {
    let plain = |origin: &str| home_node_origin(origin).unwrap_or_else(|| origin.to_owned());
    plain(one) == plain(other)
}

fn staleness(
    node: &Node,
    parcel: &Parcel,
    newest: &std::collections::BTreeMap<agency_proto::Id, u64>,
) -> Option<Stale> {
    match &parcel.body {
        ParcelBody::Envelope(signed) => {
            signed.body.is_expired(node.now()).then_some(Stale::Expired)
        }
        ParcelBody::Org(doc) => {
            // A parcel is kept while the definition it is judged by cannot be read: it is dropped on what is known.
            let Ok(Some(latest)) = node.store().load_org(&doc.body.org) else {
                return None;
            };
            let is_placed = latest
                .body
                .teams()
                .any(|team| is_same_node(&team.node, &parcel.to));
            let is_older_than_a_waiting_one = newest
                .get(&doc.body.org)
                .is_some_and(|version| *version > doc.body.version);
            (!is_placed && is_older_than_a_waiting_one).then_some(Stale::Superseded)
        }
        ParcelBody::Device(_) => None,
        ParcelBody::Message(signed) => signed.body.is_expired(node.now()).then_some(Stale::Expired),
    }
}

/// What a sweep leaves: the parcels still to deliver, and the refusals it made.
struct Swept {
    kept: Vec<Parcel>,
    refused: Vec<Outcome>,
}

/// Settles the parcels that are of no use any more, and answers the others, and the refusals made.
async fn sweep(node: &Node, parcels: Vec<Parcel>) -> Result<Swept> {
    let newest = newest_waiting(&parcels);
    let mut swept = Swept {
        kept: vec![],
        refused: vec![],
    };
    for parcel in parcels {
        match staleness(node, &parcel, &newest) {
            Some(Stale::Expired) => {
                let outcome = expiry(node, &parcel);
                tell_here(node, &parcel, MessageState::Expired, None).await;
                settle(node, &parcel, &outcome)?;
                swept.refused.push(outcome);
            }
            Some(Stale::Superseded) => node.store().remove_parcel(&parcel.id)?,
            None => swept.kept.push(parcel),
        }
    }
    Ok(swept)
}

/// How many receiving nodes are delivered to at once. A node that does not answer holds one of these for its
/// timeout, not the whole outbox.
pub const NODES_AT_ONCE: usize = 8;

/// The lanes (see `lane`) a delivery has in hand, so that two calls of `deliver_due` never deliver one lane at once.
#[derive(Default)]
pub(crate) struct LanesInFlight(std::sync::Mutex<std::collections::BTreeSet<String>>);

/// A lane in a delivery's hand, until it is dropped.
pub(crate) struct LaneHeld<'a> {
    lanes: &'a LanesInFlight,
    lane: String,
}

impl LanesInFlight {
    fn held(&self) -> std::sync::MutexGuard<'_, std::collections::BTreeSet<String>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// `lane`, unless another delivery has it. The guard is made only for a lane taken here: dropping one lets the lane
    /// go, so one made for a lane another delivery has would free that lane while it is still delivered.
    fn take(&self, lane: String) -> Option<LaneHeld<'_>> {
        let is_free = self.held().insert(lane.clone());
        is_free.then(|| LaneHeld { lanes: self, lane })
    }
}

impl Drop for LaneHeld<'_> {
    fn drop(&mut self) {
        self.lanes.held().remove(&self.lane);
    }
}

/// Delivers every parcel whose next attempt is due: to each receiving node (each team's runtime, for a team on this
/// node) in the order the parcels were queued
/// (so that versions of an org arrive in order), and to several nodes at once. Once a node is unreachable, its
/// other parcels wait for their next attempt instead of each waiting for the same timeout now; and a version that
/// is waiting for its next attempt holds back the later versions of its org for that node, and an answer that is still
/// to be delivered holds back the later answers to its request. A lane that another call
/// is delivering is left to it, so calls may overlap: one that waits for a node or a runtime that does not answer
/// holds back that lane only, and the next call delivers the others.
pub async fn deliver_due(node: &Node) -> Result<Vec<Outcome>> {
    use futures_util::stream::{self, StreamExt};
    let lanes: std::collections::BTreeSet<String> = pending(node)?
        .iter()
        .map(|parcel| lane(node, parcel))
        .collect();
    let delivered: Vec<Result<Vec<Outcome>>> = stream::iter(lanes)
        .map(|lane| deliver_lane(node, lane))
        .buffer_unordered(NODES_AT_ONCE)
        .collect()
        .await;
    let mut outcomes = vec![];
    for one in delivered {
        outcomes.extend(one?);
    }
    Ok(outcomes)
}

/// The parcels that wait for one another: those for one receiving node, except that a decision for a team on this
/// node waits only for that team's runtime, so a runtime that does not answer holds back no other team's decisions.
fn lane(node: &Node, parcel: &Parcel) -> String {
    match &parcel.body {
        ParcelBody::Envelope(signed) if is_applied_here(node, parcel) => {
            format!("{} {}/{}", parcel.to, signed.body.org, signed.body.team)
        }
        ParcelBody::Message(signed) if is_applied_here(node, parcel) => {
            format!("{} {}/{}", parcel.to, signed.body.org, signed.body.team)
        }
        _ => parcel.to.clone(),
    }
}

/// The org whose version a parcel carries, if it carries one.
fn org_of(parcel: &Parcel) -> Option<&agency_proto::Id> {
    match &parcel.body {
        ParcelBody::Org(doc) => Some(&doc.body.org),
        _ => None,
    }
}

/// `deliver_in_order` for the parcels of `lane`, unless another delivery has the lane in hand. They are read once the
/// lane is in hand, so a parcel another delivery settled meanwhile is not sent again.
async fn deliver_lane(node: &Node, lane_of_parcels: String) -> Result<Vec<Outcome>> {
    let Some(_held) = node.outbox_lanes().take(lane_of_parcels.clone()) else {
        return Ok(vec![]);
    };
    let parcels = pending(node)?
        .into_iter()
        .filter(|parcel| lane(node, parcel) == lane_of_parcels)
        .collect();
    deliver_in_order(node, parcels).await
}

/// The parcels for one node, oldest first: each that is due is delivered, until one finds the node unreachable.
/// A version that is not due yet holds back the later versions of its org, which the node could take only after it,
/// and an answer waits while an earlier one to its request is still here.
async fn deliver_in_order(node: &Node, parcels: Vec<Parcel>) -> Result<Vec<Outcome>> {
    let Swept {
        kept: mut parcels,
        refused: mut outcomes,
    } = sweep(node, parcels).await?;
    // Two versions of an org queued in the same second go in version order: a node takes only the next one. Two
    // decisions of the same second go in the order the node kept them: an envelope's id is random.
    let version = |parcel: &Parcel| match &parcel.body {
        ParcelBody::Org(doc) => doc.body.version,
        _ => 0,
    };
    parcels.sort_by(|one, other| {
        (&one.queued_at, version(one), one.order, &one.id).cmp(&(
            &other.queued_at,
            version(other),
            other.order,
            &other.id,
        ))
    });
    let now = node.now();
    let mut waiting_orgs: Vec<agency_proto::Id> = vec![];
    for parcel in &parcels {
        let org = org_of(parcel);
        if org.is_some_and(|org| waiting_orgs.contains(org)) {
            continue;
        }
        let is_due = clock::parse(&parcel.next_at).is_none_or(|at| at <= now);
        if !is_due {
            waiting_orgs.extend(org.cloned());
            continue;
        }
        if is_behind_an_answer(node, parcel)? {
            continue;
        }
        let outcome = deliver(node, parcel).await?;
        let is_unreachable = matches!(outcome, Outcome::Unreachable(_));
        outcomes.push(outcome);
        if is_unreachable {
            break;
        }
    }
    Ok(outcomes)
}

#[cfg(test)]
mod tests {
    use super::{is_retryable, LanesInFlight};

    #[test]
    fn a_lane_is_in_one_deliverys_hand_until_it_lets_go() {
        let lanes = LanesInFlight::default();
        let first = lanes.take("app".into()).expect("a free lane");
        assert!(
            lanes.take("app".into()).is_none(),
            "another delivery has it"
        );
        assert!(
            lanes.take("app".into()).is_none(),
            "a refused take leaves the lane with the delivery that has it"
        );
        let other = lanes.take("web".into()).expect("another lane is free");
        drop(first);
        assert!(lanes.take("app".into()).is_some(), "free once let go");
        drop(other);
    }

    #[test]
    fn only_timeouts_rate_limits_and_server_errors_are_retried() {
        for retried in [408, 429, 500, 502, 503, 599] {
            assert!(is_retryable(retried), "{retried}");
        }
        for refused in [400, 401, 403, 404, 409, 413, 600] {
            assert!(!is_retryable(refused), "{refused}");
        }
    }
}
